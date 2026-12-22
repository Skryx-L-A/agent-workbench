//! Tests of the start form of each harness.

use std::path::PathBuf;

use super::*;

fn w(t: &[&str]) -> Vec<String> {
    t.iter().map(|x| (*x).to_owned()).collect()
}

/// The value of `--additional-mcp-config` for the home folder `heim` as the system joins the path: under Windows the
/// separator after `heim` is `\` (`Path::join`), the rest stays as written.
fn mcp(heim: &str) -> String {
    let trenner = if cfg!(windows) { '\\' } else { '/' };
    format!("@{heim}{trenner}.copilot/wb-mcp.json")
}

#[test]
#[allow(clippy::too_many_lines)]
fn each_harness_gets_the_argv_of_the_table() {
    let heim = PathBuf::from("/srv/beispiel/heim");
    assert_eq!(
        argv(
            "pi",
            Path::new("/srv/bin/pi"),
            "qwen3:8b",
            &heim,
            &[],
            None,
            &[]
        ),
        w(&[
            "/srv/bin/pi",
            "--provider",
            "wb-lokal",
            "--model",
            "qwen3:8b"
        ])
    );
    assert_eq!(
        argv(
            "copilot",
            Path::new("/srv/bin/copilot"),
            "claude-sonnet-5.5",
            &heim,
            &[],
            None,
            &[]
        ),
        w(&[
            "/srv/bin/copilot",
            "--model",
            "claude-sonnet-5.5",
            "--disable-builtin-mcps",
            "--additional-mcp-config",
            mcp("/srv/beispiel/heim").as_str()
        ])
    );
    assert_eq!(
        argv(
            "copilot",
            Path::new("/srv/bin/copilot"),
            "auto",
            &heim,
            &[],
            None,
            &[]
        ),
        w(&[
            "/srv/bin/copilot",
            "--model",
            "auto",
            "--auto-tier",
            "efficiency",
            "--disable-builtin-mcps",
            "--additional-mcp-config",
            mcp("/srv/beispiel/heim").as_str()
        ])
    );
    assert_eq!(
        argv(
            "claude",
            Path::new("/srv/bin/claude"),
            "claude-sonnet-5-5",
            &heim,
            &[],
            None,
            &[]
        ),
        w(&[
            "/srv/bin/claude",
            "--model",
            "claude-sonnet-5-5",
            "--mcp-config",
            "/srv/beispiel/heim/.claude/wb-mcp.json",
            "--strict-mcp-config"
        ])
    );
    // the model stays one element, whatever it holds
    let a = argv("pi", Path::new("/p"), "a --b", &heim, &[], None, &[]);
    assert_eq!(a.last().map(String::as_str), Some("a --b"));
    // the tools of the settings block go to copilot only, after the MCP file
    let werkzeuge = [
        einstellungen::Werkzeug::SuchMcp,
        einstellungen::Werkzeug::Shell,
    ];
    let c = argv(
        "copilot",
        Path::new("/srv/bin/copilot"),
        "auto",
        &heim,
        &werkzeuge,
        None,
        &[],
    );
    assert_eq!(
        c[c.len() - 6..].to_vec(),
        [
            "--additional-mcp-config",
            mcp("/srv/beispiel/heim").as_str(),
            "--allow-tool",
            "such-mcp",
            "--allow-tool",
            "shell"
        ]
    );
    assert_eq!(c[0], "/srv/bin/copilot");
    assert_eq!(
        argv("pi", Path::new("/p"), "m", &heim, &werkzeuge, None, &[]).len(),
        5
    );
    assert_eq!(
        argv("claude", Path::new("/p"), "m", &heim, &werkzeuge, None, &[]).len(),
        6
    );
    // auto is a word of copilot only
    assert_eq!(
        argv("pi", Path::new("/p"), "auto", &heim, &[], None, &[]).len(),
        5
    );
}

#[test]
fn copilot_gets_managed_settings_that_admit_only_the_server_of_its_mcp_file() {
    let such = Path::new("/usr/lib/werkbank/such-mcp");
    let t = copilot_verwaltet(such);
    assert_eq!(
        t,
        "{\"strictPluginOnlyCustomization\":[\"hooks\",\"agents\",\"extensions\"],\"allowManagedHooksOnly\":true,\"allowedMcpServers\":[{\"serverCommand\":[\"/usr/lib/werkbank/such-mcp\"]}],\"strictKnownMarketplaces\":[]}\n"
    );
    assert!(einstellungen::json::lesen(t.as_bytes()).is_ok());
    assert!(
        einstellungen::json::lesen(copilot_verwaltet(Path::new("/a\"b\\c")).as_bytes()).is_ok(),
        "escaped"
    );
    // the admitted command is the one of the MCP file, without arguments
    assert!(copilot_mcp(such).contains("\"command\":\"/usr/lib/werkbank/such-mcp\",\"args\":[]"));
    // the lock of "mcp" and the managed-only overlay of MCP would block that server too (measured with 1.0.116)
    assert!(!t.contains("\"mcp\""), "{t}");
    assert!(!t.contains("allowManagedMcpServersOnly"), "{t}");
    assert!(u64::try_from(t.len()).is_ok_and(|n| n <= einschluss::DATEN_MAX));
}

/// The managed settings of claude: the hook turns every fault into code 2 and ends a hanging gate before its own time is
/// over, since Claude Code stops a call for code 2 only.
#[test]
fn claude_gets_managed_settings_with_a_hook_that_fails_closed() {
    let such = Path::new("/usr/lib/werkbank/such-mcp");
    let t = claude_verwaltet(such, Path::new("/usr/lib/werkbank/werkbank-gate"));
    let w: serde_json::Value = serde_json::from_str(&t).expect("json");
    assert_eq!(
        w,
        serde_json::json!({
            "allowManagedHooksOnly": true,
            "allowedMcpServers": [{"serverCommand": ["/usr/lib/werkbank/such-mcp"]}],
            "strictKnownMarketplaces": [],
            "permissions": {"disableBypassPermissionsMode": "disable"},
            "hooks": {"PreToolUse": [{"matcher": "*", "hooks": [{
                "type": "command",
                "command": "/usr/bin/timeout 20 /usr/bin/env -i PATH=/usr/bin:/bin '/usr/lib/werkbank/werkbank-gate' pruefe --format claude --ereignis vor || exit 2",
                "timeout": 30
            }]}]}
        })
    );
    assert!(t.len() <= usize::try_from(einschluss::DATEN_MAX).expect("size"));
    // a quote in the path of the program stays inside its word of the shell
    let t = claude_verwaltet(such, Path::new("/a'b/gate"));
    let w: serde_json::Value = serde_json::from_str(&t).expect("json");
    let befehl = w["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .expect("command");
    assert!(befehl.contains(r"'/a'\''b/gate' pruefe"), "{befehl}");
}

/// The command of the hook, run by a real shell: a gate that allows gives 0, every other end gives 2.
#[cfg(target_os = "linux")]
#[test]
fn the_hook_of_claude_gives_two_for_every_fault_of_the_gate() {
    for (programm, soll) in [
        ("/usr/bin/true", 0),
        ("/usr/bin/false", 2),
        ("/werkbank-fehlt/gate", 2),
    ] {
        let t = claude_verwaltet(Path::new("/x"), Path::new(programm));
        let w: serde_json::Value = serde_json::from_str(&t).expect("json");
        let befehl = w["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .expect("command")
            .to_owned();
        let ende = std::process::Command::new("/bin/sh")
            .args(["-c", &befehl])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("shell");
        assert_eq!(ende.code(), Some(soll), "{programm}");
    }
}

#[test]
fn the_files_are_the_provider_of_pi_and_the_mcp_file_of_copilot() {
    let anbieter = pi_anbieter("qwen3:8b", false);
    assert_eq!(
        anbieter,
        "{\"providers\":{\"wb-lokal\":{\"baseUrl\":\"http://127.0.0.1:11434/v1\",\"api\":\"openai-completions\",\"apiKey\":\"wb-ohne-schluessel\",\"models\":[{\"id\":\"qwen3:8b\"}]}}}\n"
    );
    assert!(einstellungen::json::lesen(anbieter.as_bytes()).is_ok());
    let mcp = copilot_mcp(Path::new("/usr/lib/werkbank/such-mcp"));
    assert_eq!(
        mcp,
        "{\"mcpServers\":{\"such-mcp\":{\"type\":\"local\",\"command\":\"/usr/lib/werkbank/such-mcp\",\"args\":[],\"tools\":[\"*\"]}}}\n"
    );
    assert!(
        einstellungen::json::lesen(pi_anbieter("a\"b", true).as_bytes()).is_ok(),
        "escaped"
    );
    assert_eq!(datei_text("codex", "m", Path::new("/x"), None, true), None);
    assert_eq!(datei_ziel("codex"), None);
    assert_eq!(
        datei_text("claude", "m", Path::new("/x"), None, true),
        Some("{\"mcpServers\":{\"such-mcp\":{\"command\":\"/x\",\"args\":[]}}}\n".to_owned())
    );
    assert_eq!(datei_ziel("claude"), Some(".claude/wb-mcp.json"));
    assert_eq!(datei_ziel("pi"), Some(".pi/agent/models.json"));
    assert_eq!(datei_ziel("copilot"), Some(".copilot/wb-mcp.json"));
    assert_eq!(
        datei_text("pi", "m", Path::new("/x"), None, false),
        Some(pi_anbieter("m", false))
    );
    // a model that thinks after the measured list carries "reasoning": true (contract 1, "Startform pi mit reasoning")
    let denkt = pi_anbieter("qwen3:8b", true);
    assert_eq!(
        denkt,
        "{\"providers\":{\"wb-lokal\":{\"baseUrl\":\"http://127.0.0.1:11434/v1\",\"api\":\"openai-completions\",\"apiKey\":\"wb-ohne-schluessel\",\"models\":[{\"id\":\"qwen3:8b\",\"reasoning\":true}]}}}\n"
    );
    assert!(einstellungen::json::lesen(denkt.as_bytes()).is_ok());
    assert_eq!(
        datei_text("pi", "m", Path::new("/x"), None, true),
        Some(pi_anbieter("m", true))
    );
    assert_eq!(
        datei_text("copilot", "m", Path::new("/x"), None, true),
        Some(copilot_mcp(Path::new("/x")))
    );
    for (h, n) in [
        ("pi", ".pi"),
        ("copilot", ".copilot"),
        ("claude", ".claude"),
    ] {
        assert_eq!(zustand_name(h), n);
    }
}

#[test]
fn the_places_match_the_fixed_places_of_the_enclosure() {
    for (h, ort) in einschluss::DATEI_ZIELE {
        let mcp_von_pi = h == "pi" && ort == PI_MCP_ZIEL;
        let schutz =
            konfigschutz_unix(h).is_some_and(|s| s.platzhalter.iter().any(|(z, _)| *z == ort));
        assert!(
            mcp_von_pi || schutz || datei_ziel(h) == Some(ort),
            "{h} {ort}"
        );
    }
    let fest: Vec<_> = einschluss::DATEI_ZIELE.iter().map(|(_, o)| *o).collect();
    assert!(fest.contains(&PI_MCP_ZIEL));
}

/// The protection of the configuration under Unix names exactly the places of the enclosure: its read-only folders are
/// those of [`einschluss::KONFIG_MASKEN`] and its files are fixed places of [`einschluss::DATEI_ZIELE`] of the same harness;
/// under Unix it has no variables, and only `copilot` and `claude` have options. Each harness of the enclosure without an entry has no
/// read-only folder.
#[test]
fn the_protection_under_unix_names_the_places_of_the_enclosure() {
    for h in ["pi", "opencode", "copilot", "claude", "codex"] {
        let masken: Vec<&str> = einschluss::konfig_masken(h).collect();
        match konfigschutz_unix(h) {
            Some(s) => {
                assert_eq!(s.nur_lesbar, masken.as_slice(), "{h}");
                let mit_optionen = ["copilot", "claude"].contains(&h);
                assert_eq!(s.optionen.is_empty(), !mit_optionen, "{h}");
                assert!(s.dateien.is_empty(), "{h}");
                assert!(
                    s.variablen.is_empty() && s.platzhalter_ordner.is_empty(),
                    "{h}"
                );
                assert!(s.leere_ordner.is_empty() && !s.sperrordner, "{h}");
                assert!(s.schreib_ordner.is_empty(), "{h}");
                for (ort, _) in s.platzhalter {
                    assert!(einschluss::DATEI_ZIELE.contains(&(h, *ort)), "{h} {ort}");
                }
            }
            None => assert!(masken.is_empty(), "{h}"),
        }
    }
    assert_eq!(
        PI_KONFIGSCHUTZ_UNIX.platzhalter,
        [
            (einschluss::PI_EINSTELLUNGEN_ZIEL, "{}\n"),
            (einschluss::PI_SCHLUESSEL_ZIEL, "{}\n")
        ]
    );
    assert_eq!(
        konfigschutz_unix("opencode"),
        Some(&OPENCODE_KONFIGSCHUTZ_UNIX)
    );
    assert_eq!(OPENCODE_KONFIGSCHUTZ_UNIX.platzhalter, [("", ""); 0]);
}

/// copilot under Unix (contract 1, "Konfigurationsorte von copilot"): the two switches, its MCP file, its file of
/// language servers and its settings file empty and read-only, no read-only folder; under Windows it has no entry yet.
#[test]
fn copilot_switches_the_tool_lsp_and_the_experimental_mode_off_and_empties_its_three_files() {
    assert_eq!(
        konfigschutz_unix("copilot"),
        Some(&COPILOT_KONFIGSCHUTZ_UNIX)
    );
    assert_eq!(konfigschutz("copilot"), None);
    let s = COPILOT_KONFIGSCHUTZ_UNIX;
    assert_eq!(
        s.optionen,
        [
            "--available-tools",
            "bash",
            "read_bash",
            "stop_bash",
            "list_bash",
            "such-mcp-brain_suche",
            "--excluded-tools",
            "lsp",
            "--no-experimental"
        ]
    );
    assert_eq!(
        s.platzhalter,
        [
            (".copilot/mcp-config.json", "{\"mcpServers\":{}}\n"),
            (".copilot/lsp-config.json", "{\"lspServers\":{}}\n"),
            (".copilot/settings.json", "{}\n"),
        ]
    );
    for (ort, inhalt) in s.platzhalter {
        assert!(
            einstellungen::json::lesen(inhalt.as_bytes()).is_ok(),
            "{ort}"
        );
        assert!(
            ort.starts_with(".copilot/") && Some(*ort) != datei_ziel("copilot"),
            "{ort}"
        );
    }
    assert!(s.nur_lesbar.is_empty() && s.platzhalter_ordner.is_empty() && s.variablen.is_empty());
    assert!(
        s.dateien.is_empty()
            && s.leere_ordner.is_empty()
            && s.schreib_ordner.is_empty()
            && !s.sperrordner
    );
}

#[test]
fn an_effort_is_exactly_one_pair_right_after_the_model() {
    let heim = PathBuf::from("/srv/beispiel/heim");
    let k = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
    assert_eq!(
        argv(
            "pi",
            Path::new("/p"),
            "qwen3:8b",
            &heim,
            &[],
            Some("low"),
            &[]
        ),
        w(&[
            "/p",
            "--provider",
            "wb-lokal",
            "--model",
            "qwen3:8b",
            "--thinking",
            "low"
        ])
    );
    assert_eq!(
        argv(
            "claude",
            Path::new("/p"),
            "m",
            &heim,
            &[],
            Some("high"),
            &neu_optionen(k)
        ),
        w(&[
            "/p",
            "--model",
            "m",
            "--effort",
            "high",
            "--mcp-config",
            "/srv/beispiel/heim/.claude/wb-mcp.json",
            "--strict-mcp-config",
            "--session-id",
            k
        ])
    );
    let c = argv(
        "copilot",
        Path::new("/p"),
        "auto",
        &heim,
        &[einstellungen::Werkzeug::Shell],
        Some("medium"),
        &fortsetzen_optionen("copilot", k).unwrap_or_default(),
    );
    assert_eq!(
        c,
        w(&[
            "/p",
            "--model",
            "auto",
            "--reasoning-effort",
            "medium",
            "--auto-tier",
            "efficiency",
            "--disable-builtin-mcps",
            "--additional-mcp-config",
            mcp("/srv/beispiel/heim").as_str(),
            "--allow-tool",
            "shell",
            &format!("--resume={k}")
        ])
    );
    // without an effort no option comes in
    assert_eq!(
        argv("claude", Path::new("/p"), "m", &heim, &[], None, &[]).len(),
        6
    );
}

#[test]
fn each_harness_has_its_option_to_continue_and_never_the_option_of_a_new_start() {
    let k = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
    assert_eq!(fortsetzen_optionen("claude", k), Some(w(&["--resume", k])));
    assert_eq!(
        fortsetzen_optionen("copilot", k),
        Some(vec![format!("--resume={k}")])
    );
    assert_eq!(fortsetzen_optionen("pi", k), Some(w(&["--session", k])));
    assert_eq!(fortsetzen_optionen("andere", k), None);
    assert_eq!(neu_optionen(k), w(&["--session-id", k]));
    for (h, o) in [
        ("claude", "--effort"),
        ("copilot", "--reasoning-effort"),
        ("pi", "--thinking"),
    ] {
        assert_eq!(effort_option(h), o);
    }
}

#[test]
fn opencode_gets_its_model_of_the_provider_and_its_effort_only_in_its_file() {
    let heim = PathBuf::from("/srv/beispiel/heim");
    // the effort never reaches the argv of opencode (its interface has no option for it), the model is one element
    for effort in [None, Some("high")] {
        assert_eq!(
            argv(
                "opencode",
                Path::new("/srv/bin/opencode"),
                "qwen3:8b",
                &heim,
                &[einstellungen::Werkzeug::Shell],
                effort,
                &[]
            ),
            w(&["/srv/bin/opencode", "--model", "wb-lokal/qwen3:8b"])
        );
    }
    assert!(!effort_im_argv("opencode"));
    assert!(
        ["claude", "copilot", "pi"]
            .iter()
            .all(|h| effort_im_argv(h))
    );
    assert_eq!(fortsetzen_optionen("opencode", "ses_x"), None);
    assert_eq!(zustand_name("opencode"), ".opencode-sitzung");
    assert_eq!(
        datei_ziel("opencode"),
        Some(".opencode-sitzung/config/opencode/opencode.json")
    );
    assert_eq!(
        opencode_konfig("qwen3:8b", None, None),
        "{\"autoupdate\":false,\"share\":\"disabled\",\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false,\"model\":\"wb-lokal/qwen3:8b\",\"provider\":{\"wb-lokal\":{\"npm\":\"@ai-sdk/openai-compatible\",\"name\":\"wb-lokal\",\"options\":{\"baseURL\":\"http://127.0.0.1:11434/v1\"},\"models\":{\"qwen3:8b\":{\"name\":\"qwen3:8b\",\"tool_call\":true}}}}}\n"
    );
    assert_eq!(
        opencode_konfig("qwen3:8b", Some("low"), None),
        "{\"autoupdate\":false,\"share\":\"disabled\",\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false,\"model\":\"wb-lokal/qwen3:8b\",\"provider\":{\"wb-lokal\":{\"npm\":\"@ai-sdk/openai-compatible\",\"name\":\"wb-lokal\",\"options\":{\"baseURL\":\"http://127.0.0.1:11434/v1\"},\"models\":{\"qwen3:8b\":{\"name\":\"qwen3:8b\",\"tool_call\":true,\"options\":{\"reasoningEffort\":\"low\"}}}}}}\n"
    );
    assert_eq!(
        datei_text("opencode", "m", Path::new("/x"), Some("max"), true),
        Some(opencode_konfig("m", Some("max"), Some(Path::new("/x"))))
    );
    for text in [
        opencode_konfig("a\"b", Some("x\"y"), Some(Path::new("/p\"q"))),
        opencode_konfig("m", None, None),
    ] {
        assert!(
            einstellungen::json::lesen(text.as_bytes()).is_ok(),
            "{text}"
        );
    }
    // no key of any kind in the file: the model path needs none (contract 1, E4)
    assert!(!opencode_konfig("m", Some("low"), Some(Path::new("/x"))).contains("apiKey"));
}

#[test]
fn opencode_gets_the_search_as_its_only_mcp_server() {
    let such = Path::new("/usr/lib/werkbank/such-mcp");
    let text = datei_text("opencode", "qwen3:8b", such, Some("low"), false).expect("file");
    assert_eq!(
        text,
        "{\"autoupdate\":false,\"share\":\"disabled\",\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false,\"model\":\"wb-lokal/qwen3:8b\",\"provider\":{\"wb-lokal\":{\"npm\":\"@ai-sdk/openai-compatible\",\"name\":\"wb-lokal\",\"options\":{\"baseURL\":\"http://127.0.0.1:11434/v1\"},\"models\":{\"qwen3:8b\":{\"name\":\"qwen3:8b\",\"tool_call\":true,\"options\":{\"reasoningEffort\":\"low\"}}}}},\"mcp\":{\"such-mcp\":{\"type\":\"local\",\"command\":[\"/usr/lib/werkbank/such-mcp\"],\"enabled\":true}}}\n"
    );
    assert_eq!(
        opencode_konfig("qwen3:8b", None, Some(such)),
        "{\"autoupdate\":false,\"share\":\"disabled\",\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false,\"model\":\"wb-lokal/qwen3:8b\",\"provider\":{\"wb-lokal\":{\"npm\":\"@ai-sdk/openai-compatible\",\"name\":\"wb-lokal\",\"options\":{\"baseURL\":\"http://127.0.0.1:11434/v1\"},\"models\":{\"qwen3:8b\":{\"name\":\"qwen3:8b\",\"tool_call\":true}}}},\"mcp\":{\"such-mcp\":{\"type\":\"local\",\"command\":[\"/usr/lib/werkbank/such-mcp\"],\"enabled\":true}}}\n"
    );
    // read as JSON: one server, the program of the session without arguments, and nothing of the model path in it
    let wert: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let server = wert["mcp"].as_object().expect("mcp");
    assert_eq!(server.len(), 1);
    assert_eq!(
        server["such-mcp"]["command"],
        serde_json::json!(["/usr/lib/werkbank/such-mcp"])
    );
    let block = server["such-mcp"].to_string();
    assert!(
        !block.contains(LOKAL_BASIS) && !block.contains("baseURL"),
        "{block}"
    );
    // a path with a quote stays one string of the list
    let schraeg = opencode_konfig("m", None, Some(Path::new("/p\"q")));
    let wert: serde_json::Value = serde_json::from_str(&schraeg).expect("JSON");
    assert_eq!(
        wert["mcp"]["such-mcp"]["command"],
        serde_json::json!(["/p\"q"])
    );
    // no other harness gets the entry, and opencode without the search has none
    for h in ["pi", "copilot"] {
        let t = datei_text(h, "m", such, None, false).expect("file");
        assert!(!t.contains("\"mcp\":"), "{h}");
    }
    assert!(!opencode_konfig("m", None, None).contains("mcp"));
}

#[test]
fn the_excerpt_names_only_option_names_and_the_values_of_model_and_effort() {
    let heim = PathBuf::from("/heim/nutzerin/heim");
    let sitzung = neu_optionen("6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b");
    let a = argv(
        "copilot",
        Path::new("/heim/nutzerin/bin/copilot"),
        "gpt-6-luna",
        &heim,
        &[einstellungen::Werkzeug::Shell],
        Some("none"),
        &sitzung,
    );
    assert_eq!(
        argv_auszug("copilot", &a),
        "copilot --model gpt-6-luna --reasoning-effort none --disable-builtin-mcps --additional-mcp-config \
         --allow-tool --session-id"
    );
    let auto = argv(
        "copilot",
        Path::new("/x/copilot"),
        "auto",
        &heim,
        &[],
        Some("low"),
        &[],
    );
    assert_eq!(
        argv_auszug("copilot", &auto),
        "copilot --model auto --reasoning-effort low --auto-tier --disable-builtin-mcps --additional-mcp-config"
    );
    let fortsetzen = fortsetzen_optionen("copilot", "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b")
        .expect("copilot continues");
    let weiter = argv(
        "copilot",
        Path::new("/x/copilot"),
        "m",
        &heim,
        &[],
        None,
        &fortsetzen,
    );
    assert_eq!(
        argv_auszug("copilot", &weiter),
        "copilot --model m --disable-builtin-mcps --additional-mcp-config --resume"
    );
    let pi = argv(
        "pi",
        Path::new("/x/pi"),
        "qwen3:8b",
        &heim,
        &[],
        Some("low"),
        &sitzung,
    );
    assert_eq!(
        argv_auszug("pi", &pi),
        "pi --provider --model qwen3:8b --thinking low --session-id"
    );
    let claude = argv(
        "claude",
        Path::new("/x/claude"),
        "m",
        &heim,
        &[],
        Some("high"),
        &[],
    );
    assert_eq!(
        argv_auszug("claude", &claude),
        "claude --model m --effort high --mcp-config --strict-mcp-config"
    );
    // opencode has no effort option: a value after a foreign option name is never taken
    let oc = w(&[
        "/x/opencode",
        "--model",
        "wb-lokal/m",
        "--thinking",
        "geheim",
    ]);
    assert_eq!(
        argv_auszug("opencode", &oc),
        "opencode --model wb-lokal/m --thinking"
    );
}

#[test]
fn no_other_value_reaches_the_excerpt() {
    // counter check: a prompt text, a path with a user name and the key of a session never appear
    let a = w(&[
        "/heim/nutzerin/bin/copilot",
        "--model",
        "gpt-6-luna",
        "--reasoning-effort",
        "none",
        "-p",
        "Geheimer Prompt-Text",
        "--additional-mcp-config",
        "@/heim/nutzerin/.copilot/wb-mcp.json",
        "--resume=6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b",
        "frei stehender Wert",
    ]);
    let z = argv_auszug("copilot", &a);
    for verboten in [
        "Geheimer", "Prompt", "nutzerin", "/heim", "6f1c2e3a", "frei", "-p ",
    ] {
        assert!(!z.contains(verboten), "{verboten} in {z}");
    }
    assert_eq!(
        z,
        "copilot --model gpt-6-luna --reasoning-effort none --additional-mcp-config --resume"
    );
}

/// `copilot` without a model (contract 1, "copilot ohne Modell"; decision of the operator, 28.11.2026): the start file
/// leaves out the model and the effort, and the argv carries neither `--model` nor `--reasoning-effort` in any form, not
/// even the fallback `none`.
#[test]
fn copilot_without_a_model_gets_neither_the_model_nor_an_effort() {
    let einst = einstellungen::lesen(
        br#"{"fassung":2,"klassen":["oeffentlich","intern"],"vorgabestufe":"intern",
"routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[]}],"kunden":[],
"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
    )
    .expect("settings");
    let heim = PathBuf::from("/heim/beispiel/heim");
    for text in [
        r#"{"fassung":2,"sitzung":"s-2","harness":"copilot","modell":null,"route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":null,"name":null,"fortsetzung_von":null}"#,
        r#"{"fassung":2,"sitzung":"s-2","harness":"copilot","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":null,"name":null,"fortsetzung_von":null}"#,
        r#"{"fassung":1,"sitzung":"s-2","harness":"copilot","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p"}"#,
    ] {
        let start = start::lesen_datei_nach(text.as_bytes(), start::Pfadform::Posix)
            .unwrap_or_else(|f| panic!("{text}: {f}"));
        let effort = start::effort(&start, &einst);
        assert_eq!(effort, None, "{text}");
        let a = argv(
            "copilot",
            Path::new("/heim/beispiel/bin/copilot"),
            start::Startform::modell(&start),
            &heim,
            &[einstellungen::Werkzeug::Shell],
            effort,
            &neu_optionen("6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"),
        );
        assert_eq!(
            a,
            w(&[
                "/heim/beispiel/bin/copilot",
                "--disable-builtin-mcps",
                "--additional-mcp-config",
                mcp("/heim/beispiel/heim").as_str(),
                "--allow-tool",
                "shell",
                "--session-id",
                "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"
            ]),
            "{text}"
        );
        assert!(
            a.iter().all(|x| !x.starts_with("--model")
                && !x.starts_with("--reasoning-effort")
                && !x.starts_with("--auto-tier")),
            "{a:?}"
        );
        let z = zeile(
            "copilot",
            start::Startform::modell(&start),
            effort,
            "cloud-beispiel",
            "s-2",
            &a,
        );
        assert_eq!(z["modell"], serde_json::Value::Null, "{text}");
        assert_eq!(z["effort"], serde_json::Value::Null, "{text}");
        assert_eq!(
            z["argv"],
            "copilot --disable-builtin-mcps --additional-mcp-config --allow-tool --session-id"
        );
    }
    // with a model the line keeps the model as text
    assert_eq!(
        zeile("copilot", "gpt-6-luna", Some("none"), "r", "s-2", &[])["modell"],
        "gpt-6-luna"
    );
}

/// The effort `weglassen` (contract 1, "Effort weglassen"; decision of the orchestrator, 28.11.2026): the model of the route
/// stays in the argv, and no `--reasoning-effort` follows it, not even the fallback `none`.
#[test]
fn copilot_with_a_left_out_effort_keeps_the_model_without_an_effort_option() {
    let einst = einstellungen::lesen(
        br#"{"fassung":2,"klassen":["oeffentlich","intern"],"vorgabestufe":"intern",
"routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","modell":"gpt-6-luna","netzziele":[]}],"kunden":[],
"effort":{"grenzen":[{"harness":"copilot","modell":"gpt-6-luna","erlaubt":["none","low","medium"],"vorgabe":"low"}]},
"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
    )
    .expect("settings");
    // stage 18 checks the left-out effort as `medium`, which the CLI then sends, so the limit allows it
    let start = start::lesen_datei_nach(
        br#"{"fassung":2,"sitzung":"s-2","harness":"copilot","modell":"gpt-6-luna","route":"cloud-beispiel","kunde":null,"arbeitsordner":"/heim/beispiel/p","effort":"weglassen","name":null,"fortsetzung_von":null}"#,
        start::Pfadform::Posix,
    )
    .expect("start");
    start::pruefen(&start, &einst).expect("valid");
    let effort = start::effort(&start, &einst);
    assert_eq!(effort, None);
    let a = argv(
        "copilot",
        Path::new("/heim/beispiel/bin/copilot"),
        start::Startform::modell(&start),
        &PathBuf::from("/heim/beispiel/heim"),
        &[],
        effort,
        &neu_optionen("6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"),
    );
    assert_eq!(
        a,
        w(&[
            "/heim/beispiel/bin/copilot",
            "--model",
            "gpt-6-luna",
            "--disable-builtin-mcps",
            "--additional-mcp-config",
            mcp("/heim/beispiel/heim").as_str(),
            "--session-id",
            "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"
        ])
    );
    let z = zeile(
        "copilot",
        start::Startform::modell(&start),
        start::effort_angabe(&start, &einst),
        "cloud-beispiel",
        "s-2",
        &a,
    );
    assert_eq!(z["effort"], "weglassen");
    assert_eq!(z["modell"], "gpt-6-luna");
    assert_eq!(
        z["argv"],
        "copilot --model gpt-6-luna --disable-builtin-mcps --additional-mcp-config --session-id"
    );
}

/// The MCP file of pi names the search tool of the session as its only server, as a local program without arguments and
/// with `exposure` `direct`; its place is the second fixed place of pi below the home.
#[test]
fn pi_gets_the_mcp_file_of_the_search() {
    let mcp = pi_mcp(Path::new("/usr/lib/werkbank/such-mcp"));
    assert_eq!(
        mcp,
        "{\"mcpServers\":{\"such-mcp\":{\"command\":\"/usr/lib/werkbank/such-mcp\",\"args\":[],\"exposure\":\"direct\"}}}\n"
    );
    assert!(einstellungen::json::lesen(mcp.as_bytes()).is_ok());
    assert!(
        einstellungen::json::lesen(pi_mcp(Path::new("/a\"b")).as_bytes()).is_ok(),
        "escaped"
    );
    assert_eq!(PI_MCP_ZIEL, ".pi/agent/mcp.json");
    assert_ne!(Some(PI_MCP_ZIEL), datei_ziel("pi"));
}

/// The lock of the read tool: only with the block `harness`, with forbidden places and for a harness outside
/// `LESEWERKZEUG_GESPERRT` the start ends with `lesewerkzeug`.
#[test]
fn the_read_tool_ends_the_start_only_with_the_block_and_forbidden_places() {
    for h in ["pi", "opencode", "claude", "x"] {
        assert_eq!(
            lesewerkzeug_offen(h, true, true),
            Some("lesewerkzeug"),
            "{h}"
        );
        assert_eq!(lesewerkzeug_offen(h, false, true), None, "{h}");
        assert_eq!(lesewerkzeug_offen(h, true, false), None, "{h}");
    }
    assert_eq!(LESEWERKZEUG_GESPERRT, ["copilot"]);
    assert_eq!(lesewerkzeug_offen("copilot", true, true), None);
    // the allow list of copilot names no tool that reads or writes a file in its own process
    for w in [
        "view",
        "glob",
        "grep",
        "rg",
        "create",
        "edit",
        "str_replace_editor",
        "apply_patch",
        "lsp",
        "sql",
        "task",
    ] {
        assert!(!COPILOT_WERKZEUGE_UNIX.contains(&w), "{w}");
        assert!(!COPILOT_KONFIGSCHUTZ_UNIX.optionen[..6].contains(&w), "{w}");
    }
}

/// The switches of the own read tools (contract 1, "Sperre des Lesewerkzeugs"): pi gets `--tools` with only its shell and
/// the search tool, opencode the entry `permission` with `*` denied first and only its shell and the search tool allowed
/// after it; no other harness gets a switch here. The lock stays: the switches change nothing of `lesewerkzeug_offen`.
#[test]
fn the_switches_of_the_read_tools_allow_only_the_shell_and_the_search_tool() {
    assert_eq!(
        werkzeug_schalter("pi"),
        w(&["--tools", "bash,mcp__such_mcp__brain_suche"])
    );
    for h in ["opencode", "copilot", "claude", "x"] {
        assert_eq!(werkzeug_schalter(h), Vec::<String>::new(), "{h}");
    }
    // the search tool of pi is the one of its MCP file (server `such-mcp`, written `such_mcp` in the tool name)
    assert!(pi_mcp(Path::new("/p/such-mcp")).contains("\"such-mcp\""));
    let text = opencode_konfig("m", None, Some(Path::new("/p/such-mcp")));
    let mit = opencode_mit_werkzeugsperre(&text).expect("object");
    assert!(
        mit.starts_with(
            r#"{"permission":{"*":"deny","bash":"allow","such-mcp_brain_suche":"allow"},"autoupdate":false,"#
        ),
        "{mit}"
    );
    assert!(mit.ends_with(&text[1..]), "the rest stays as it was");
    assert!(einstellungen::json::lesen(mit.as_bytes()).is_ok(), "{mit}");
    assert!(!text.contains("permission"), "without the block no entry");
    assert_eq!(opencode_mit_werkzeugsperre("[]"), None);
    // no read or write tool of pi or opencode is allowed
    for t in [
        "read",
        "grep",
        "find",
        "ls",
        "glob",
        "list",
        "edit",
        "write",
        "apply_patch",
        "patch",
        "lsp",
    ] {
        assert!(!PI_WERKZEUGE_UNIX.contains(&t), "{t}");
        assert!(!OPENCODE_WERKZEUGE_UNIX.contains(&t), "{t}");
    }
    for h in ["pi", "opencode", "claude"] {
        assert_eq!(
            lesewerkzeug_offen(h, true, true),
            Some("lesewerkzeug"),
            "{h}"
        );
    }
}
