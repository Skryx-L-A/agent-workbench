use super::*;

const KIND: &str = r"C:\Program Files\Werkbank\bin\wb-dienst.exe";
/// The ticket of the bytes 0 to 31 (`crate::schein`).
const SCHEIN: &str = "wbs_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const AC: &str = r"C:\Users\p\AppData\Local\Packages\wb.0123456789abcdef0123456789abcdef\AC";
/// The folder of `rg.exe` of the product of [`KIND`].
const RG: &str = r"C:\Program Files\Werkbank\lib\rg";
/// The folder `konfig` of the session of `opencode` in the tests.
const OC_KONFIG: &str = r"C:\oc";

fn orte(programmordner: &[String]) -> Orte<'_> {
    Orte {
        system: r"C:\Windows",
        container: AC,
        lokal: r"C:\Users\p\AppData\Local",
        programmordner,
        rg: RG,
    }
}

const SUCH_MCP: &str = r"C:\Program Files\Werkbank\bin\such-mcp.exe";
const PIPE: &str = r"\\.\pipe\wb-such-0123456789abcdef0123456789abcdef";

/// The command of the search tool of the tests.
fn such() -> Vec<String> {
    such_befehl(Path::new(SUCH_MCP), PIPE).expect("value of the test")
}

#[test]
fn the_search_tool_is_the_program_with_the_pipe_of_the_session() {
    assert_eq!(such(), [SUCH_MCP, "--socket", PIPE]);
    for pipe in [
        "",
        r"\\.\pipe\wb-such-",
        r"\\.\pipe\wb-such-0123456789abcdef0123456789abcde",
        r"\\.\pipe\wb-such-0123456789abcdef0123456789abcdef0",
        r"\\.\pipe\wb-such-0123456789ABCDEF0123456789abcdef",
        r"\\.\pipe\fremd-0123456789abcdef0123456789abcdef",
        "/run/brain/such.sock",
    ] {
        assert_eq!(such_befehl(Path::new(SUCH_MCP), pipe), None, "{pipe}");
    }
}

#[test]
fn opencode_names_the_search_tool_with_its_pipe_as_its_only_mcp_server() {
    let t = opencode_konfig("qwen3:8b", Some("low"), 40001, SCHEIN, &such())
        .expect("value of the test");
    let wert: serde_json::Value = serde_json::from_str(&t).expect("JSON");
    assert_eq!(
        wert["mcp"],
        serde_json::json!({"such-mcp": {"type": "local", "command": [SUCH_MCP, "--socket", PIPE], "enabled": true}})
    );
    assert_eq!(
        wert["provider"]["wb-lokal"]["options"]["baseURL"].as_str(),
        Some("http://127.0.0.1:40001/v1")
    );
    assert_eq!(t.matches("\"baseURL\"").count(), 1, "{t}");
}

#[test]
fn without_the_pipe_opencode_has_no_configuration_and_no_environment() {
    assert_eq!(opencode_konfig("m", None, 40001, SCHEIN, &[]), None);
    let ordner = [];
    assert_eq!(
        umgebung(
            "opencode",
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(r"C:\k"),
            None,
            SCHEIN,
            None
        ),
        None
    );
    assert_eq!(
        umgebung(
            "opencode",
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(OC_KONFIG),
            Some(&[]),
            SCHEIN,
            None
        ),
        None
    );
    // pi does not take the search tool from here: the same call without it changes nothing for pi
    assert_eq!(
        umgebung(
            "pi",
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(r"C:\pi"),
            None,
            SCHEIN,
            None
        ),
        umgebung(
            "pi",
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(r"C:\pi"),
            Some(&such()),
            SCHEIN,
            None
        ),
    );
}

#[test]
fn opencode_reads_no_configuration_of_the_working_folder() {
    let ordner = [];
    let v = umgebung(
        "opencode",
        &orte(&ordner),
        40001,
        "m",
        None,
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    assert_eq!(wert(&v, "OPENCODE_DISABLE_PROJECT_CONFIG"), Some("1"));
    assert!(
        einschluss::OPENCODE_UMGEBUNG.contains(&("OPENCODE_DISABLE_PROJECT_CONFIG", "1")),
        "the same switch as under Unix"
    );
    let pi = umgebung(
        "pi",
        &orte(&ordner),
        40001,
        "m",
        None,
        Some(r"C:\pi"),
        None,
        SCHEIN,
        None,
    )
    .expect("value of the test");
    assert_eq!(wert(&pi, "OPENCODE_DISABLE_PROJECT_CONFIG"), None);
}

fn wert<'a>(v: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let mut treffer = v.iter().filter(|(n, _)| n == name).map(|(_, w)| w.as_str());
    let w = treffer.next();
    assert!(treffer.next().is_none(), "{name} twice");
    w
}

#[test]
fn the_product_folder_and_bun_hang_off_the_folder_of_the_starter() {
    let k = Path::new(KIND);
    assert_eq!(
        produktordner(k).as_deref(),
        Some(r"C:\Program Files\Werkbank")
    );
    assert_eq!(
        bun(k).as_deref(),
        Some(r"C:\Program Files\Werkbank\lib\bun\bun.exe")
    );
}

#[test]
fn a_starter_without_two_parents_has_no_product_folder() {
    for k in [
        r"wb-dienst.exe",
        r"bin\wb-dienst.exe",
        r"C:\wb-dienst.exe",
        r"C:\bin\wb-dienst.exe",
        r"C:\Werkbank\bin\",
        r"\bin\wb-dienst.exe",
        r"C:/Werkbank/bin/wb-dienst.exe",
        "",
    ] {
        assert_eq!(produktordner(Path::new(k)), None, "{k}");
        assert_eq!(bun(Path::new(k)), None, "{k}");
    }
    assert_eq!(
        produktordner(Path::new(r"C:\a\b\c")).as_deref(),
        Some(r"C:\a")
    );
}

fn agent<'a>(harness: &'a str, effort: Option<&'a str>) -> Agent<'a> {
    Agent {
        harness,
        programm: Path::new(r"C:\Program Files\Werkbank\lib\pi\dist\bundle\cli.js"),
        kind: Path::new(KIND),
        modell: "qwen3:8b",
        effort,
        recall: false,
        konfig: Some(KONFIG),
        sitzung: &[],
    }
}

const KONFIG: &str = r"C:\Users\b\AppData\Local\agent-workbench\sitzungen\s-1\konfig";

const HUELLE: &str = r"C:\Program Files\Werkbank\lib\gate\pi\wb-gate.js";
const RECALL: &str = r"C:\Program Files\Werkbank\lib\brain\pi\wb-recall.js";

#[test]
fn pi_starts_with_bun_without_install_then_the_options_of_the_gate_then_the_argv_of_the_unix_form()
{
    let v = agent_argv(&agent("pi", Some("high"))).expect("value of the test");
    assert_eq!(
        v,
        [
            r"C:\Program Files\Werkbank\lib\bun\bun.exe",
            "--no-install",
            r"--config=C:\Users\b\AppData\Local\agent-workbench\sitzungen\s-1\konfig\bunfig.toml",
            r"--tsconfig-override=C:\Users\b\AppData\Local\agent-workbench\sitzungen\s-1\konfig\tsconfig.json",
            "--no-env-file",
            r"C:\Program Files\Werkbank\lib\pi\dist\bundle\cli.js",
            "--no-extensions",
            "-e",
            HUELLE,
            "-e",
            "builtin:mcp",
            "--no-approve",
            "--no-skills",
            "--no-session",
            "--provider",
            "wb-lokal",
            "--model",
            "qwen3:8b",
            "--thinking",
            "high",
        ]
    );
    assert_eq!(BUN_OPTIONEN, ["--no-install"]);
    assert_eq!(PI_WINDOWS_OPTIONEN, ["--no-skills"]);
}

/// With a conversation the session options come last and `pi` loses `--no-session`, which would win over them; nothing else of
/// the argv changes, for `pi` and for `copilot`.
#[test]
fn the_session_options_come_last_and_pi_then_writes_its_conversation() {
    let kennung = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
    for harness in ["pi", "copilot"] {
        let ohne = agent_argv(&agent(harness, None)).expect("argv");
        for optionen in [
            crate::harness::neu_optionen(kennung),
            crate::harness::fortsetzen_optionen(harness, kennung).expect("option"),
        ] {
            let mut a = agent(harness, None);
            a.sitzung = &optionen;
            let mut soll: Vec<String> = ohne
                .iter()
                .filter(|x| *x != PI_OHNE_GESPRAECH)
                .cloned()
                .collect();
            soll.extend(optionen.iter().cloned());
            assert_eq!(agent_argv(&a).expect("argv"), soll, "{harness}");
        }
        assert_eq!(ohne.iter().any(|x| x == PI_OHNE_GESPRAECH), harness == "pi");
    }
}

/// Bun under `pi` reads nothing the agent can write: an empty `bunfig.toml` and a `tsconfig.json` with `{}` in the read-only
/// `konfig` instead of the ones of the working folder, and no `.env` file; `pi` finds read-only placeholders for the files and
/// folders it reads in `konfig`, which lets the container make its lock folders. `opencode` has its empty `cache` and no lock
/// folders. Without `konfig` there is no argv.
#[test]
fn bun_under_pi_reads_its_configuration_only_from_konfig() {
    use crate::harness::{PI_KONFIGSCHUTZ, konfigschutz, schutz_optionen};
    assert_eq!(konfigschutz("pi"), Some(&PI_KONFIGSCHUTZ));
    assert_eq!(PI_KONFIGSCHUTZ.optionen, ["--no-env-file"]);
    assert_eq!(
        PI_KONFIGSCHUTZ.dateien,
        [
            ("bunfig.toml", "--config=", ""),
            ("tsconfig.json", "--tsconfig-override=", "{}")
        ]
    );
    assert_eq!(PI_KONFIGSCHUTZ.variablen, ["XDG_CONFIG_HOME"]);
    assert_eq!(PI_KONFIGSCHUTZ.leere_ordner, &[] as &[(&str, &str)]);
    assert_eq!(
        PI_KONFIGSCHUTZ.platzhalter,
        [
            ("auth.json", "{}"),
            ("settings.json", "{}"),
            ("trust.json", "{}"),
            ("mcp-auth.json", "{}"),
            ("models-store.json", "{}"),
            ("keybindings.json", "{}"),
            ("AGENTS.override.md", ""),
            ("AGENTS.md", ""),
            ("CLAUDE.md", ""),
            ("SYSTEM.md", ""),
            ("APPEND_SYSTEM.md", "")
        ]
    );
    assert_eq!(
        PI_KONFIGSCHUTZ.platzhalter_ordner,
        [
            "bin",
            "extensions",
            "git",
            "npm",
            "prompts",
            "sessions",
            "skills",
            "themes"
        ]
    );
    const { assert!(PI_KONFIGSCHUTZ.sperrordner) };
    let oc = crate::harness::OPENCODE_KONFIGSCHUTZ;
    assert!(!oc.sperrordner);
    for h in ["copilot", "claude"] {
        assert_eq!(konfigschutz(h), None, "{h}");
    }
    assert_eq!(
        schutz_optionen(&PI_KONFIGSCHUTZ, r"C:\k"),
        [
            r"--config=C:\k\bunfig.toml",
            r"--tsconfig-override=C:\k\tsconfig.json",
            "--no-env-file"
        ]
    );
    let mut a = agent("pi", None);
    a.konfig = None;
    assert_eq!(agent_argv(&a), None);
    let mut o = agent("opencode", None);
    o.konfig = None;
    assert!(agent_argv(&o).is_some());
}

/// Where the options of `pi` begin in the argv `v` of Bun: right after the program `cli.js`, which follows the options of Bun.
fn optionen_ab(v: &[String]) -> usize {
    let cli = v
        .iter()
        .position(|x| x.ends_with(r"\dist\bundle\cli.js"))
        .expect("cli.js in the argv");
    assert!(
        v[1..cli].iter().all(|x| x.starts_with("--")),
        "only options of Bun before cli.js: {v:?}"
    );
    cli + 1
}

/// opencode under Windows reads its folder of configuration from `konfig\opencode`: `XDG_CONFIG_HOME` points there, and the
/// start makes the folder with an empty `node_modules`, the lock file of the enclosure under Unix and an empty `.gitignore`,
/// so opencode installs nothing and writes nothing; besides, the empty `cache` for `XDG_CACHE_HOME`. No option of the
/// runtime and no file named by an option.
#[test]
fn opencode_reads_its_configuration_only_from_konfig() {
    use crate::harness::{OPENCODE_KONFIGSCHUTZ, konfigschutz, schutz_optionen};
    assert_eq!(konfigschutz("opencode"), Some(&OPENCODE_KONFIGSCHUTZ));
    assert_eq!(OPENCODE_KONFIGSCHUTZ.variablen, ["XDG_CONFIG_HOME"]);
    assert_eq!(
        OPENCODE_KONFIGSCHUTZ.platzhalter_ordner,
        ["opencode", r"opencode\node_modules", r"cache\opencode\bin"]
    );
    assert_eq!(OPENCODE_KONFIGSCHUTZ.schreib_ordner, [r"cache\opencode"]);
    assert_eq!(
        OPENCODE_KONFIGSCHUTZ.platzhalter,
        [
            (
                r"opencode\package-lock.json",
                einschluss::OPENCODE_SPERRE_INHALT
            ),
            (r"opencode\.gitignore", ""),
        ]
    );
    assert_eq!(
        OPENCODE_KONFIGSCHUTZ.leere_ordner,
        [("cache", "XDG_CACHE_HOME")]
    );
    assert_eq!(OPENCODE_KONFIGSCHUTZ.dateien, [("", "", ""); 0]);
    assert_eq!(OPENCODE_KONFIGSCHUTZ.nur_lesbar, [""; 0]);
    assert_eq!(
        schutz_optionen(&OPENCODE_KONFIGSCHUTZ, r"C:\k"),
        Vec::<String>::new()
    );
    // the same names as the places of the enclosure under Unix
    for (ort, _) in OPENCODE_KONFIGSCHUTZ.platzhalter {
        let unix = format!(".opencode-sitzung/config/{}", ort.replace('\\', "/"));
        assert!(
            [
                einschluss::OPENCODE_SPERRE,
                einschluss::OPENCODE_KONFIG_GITIGNORE
            ]
            .contains(&unix.as_str()),
            "{ort}"
        );
    }
    assert_eq!(
        format!(
            ".opencode-sitzung/config/{}",
            OPENCODE_KONFIGSCHUTZ.platzhalter_ordner[1].replace('\\', "/")
        ),
        einschluss::OPENCODE_MODULE
    );
}

/// The recall shell stands after the shell of the gate and before `builtin:mcp`, as under Linux, and only when its check
/// passed.
#[test]
fn pi_loads_the_recall_shell_after_the_gate_only_when_it_passed() {
    let mut a = agent("pi", None);
    a.recall = true;
    let v = agent_argv(&a).expect("value of the test");
    let ab = optionen_ab(&v);
    assert_eq!(
        v[ab..ab + 8],
        [
            "--no-extensions",
            "-e",
            HUELLE,
            "-e",
            RECALL,
            "-e",
            "builtin:mcp",
            "--no-approve"
        ]
    );
    let ohne = agent_argv(&agent("pi", None)).expect("value of the test");
    assert!(!ohne.iter().any(|x| x == RECALL), "{ohne:?}");
    assert_eq!(ohne.len() + 2, v.len());
}

/// The options of the gate are those of the Linux start, with the paths of the product folder.
#[test]
fn the_options_of_the_gate_are_those_of_linux() {
    let gate = crate::gate::Gate {
        pi_huelle: std::path::PathBuf::from(HUELLE),
        pi_recall: Some(std::path::PathBuf::from(RECALL)),
        ..crate::gate::Gate::installation()
    };
    for recall in [false, true] {
        let mut a = agent("pi", None);
        a.recall = recall;
        let v = agent_argv(&a).expect("value of the test");
        let n = gate.pi_optionen(recall).len();
        let ab = optionen_ab(&v);
        assert_eq!(v[ab..ab + n], gate.pi_optionen(recall), "{recall}");
    }
}

#[test]
fn the_shells_and_the_gate_program_hang_off_the_product_folder() {
    let k = Path::new(KIND);
    assert_eq!(pi_huelle(k).as_deref(), Some(HUELLE));
    assert_eq!(pi_recall(k).as_deref(), Some(RECALL));
    assert_eq!(
        gate_programm(k).as_deref(),
        Some(r"C:\Program Files\Werkbank\bin\wb-gate.exe")
    );
    for k in [r"wb-dienst.exe", r"C:\wb-dienst.exe"] {
        let k = Path::new(k);
        assert_eq!(pi_huelle(k), None);
        assert_eq!(pi_recall(k), None);
        assert_eq!(gate_programm(k), None);
    }
}

/// The MCP file of `pi` names exactly the search tool of the session with its pipe, `exposure` `direct`, as the Unix form
/// with the arguments of the Windows command.
#[test]
fn the_mcp_file_of_pi_names_only_the_search_tool_with_its_pipe() {
    let t = pi_mcp(&such()).expect("value of the test");
    assert!(t.ends_with("}\n"), "{t}");
    let wert: serde_json::Value = serde_json::from_str(&t).expect("JSON");
    assert_eq!(
        wert,
        serde_json::json!({"mcpServers": {"such-mcp": {"command": SUCH_MCP, "args": ["--socket", PIPE], "exposure": "direct"}}})
    );
    assert_eq!(pi_mcp(&[]), None);
    let unix = crate::harness::pi_mcp(Path::new(SUCH_MCP));
    assert_eq!(
        pi_mcp(&[SUCH_MCP.to_owned()]).as_deref(),
        Some(unix.as_str())
    );
}

#[test]
fn pi_without_a_product_folder_has_no_argv() {
    let mut a = agent("pi", None);
    a.kind = Path::new("wb-dienst.exe");
    assert_eq!(agent_argv(&a), None);
}

#[test]
fn opencode_starts_its_program_with_the_model_of_the_provider_and_no_effort_option() {
    let mut a = agent("opencode", Some("high"));
    a.programm = Path::new(r"C:\Program Files\Werkbank\lib\opencode\opencode.exe");
    assert_eq!(
        agent_argv(&a).expect("value of the test"),
        [
            r"C:\Program Files\Werkbank\lib\opencode\opencode.exe",
            "--model",
            "wb-lokal/qwen3:8b",
        ]
    );
}

#[test]
fn every_other_harness_has_no_form_under_windows() {
    for h in ["claude", "codex", ""] {
        assert_eq!(agent_argv(&agent(h, None)), None, "{h}");
    }
}

#[test]
fn the_starter_gets_the_form_geerbt_and_then_the_agent() {
    let a = ["bun.exe".to_owned(), "cli.js".to_owned()];
    let v = starter_argv(
        Path::new(KIND),
        "wb.0123456789abcdef0123456789abcdef",
        &"ab".repeat(32),
        "s-1",
        &[40001, 40002],
        &a,
    );
    assert_eq!(
        v,
        [
            KIND,
            "--starter",
            "geerbt",
            "--einschluss",
            "wb.0123456789abcdef0123456789abcdef",
            &"ab".repeat(32),
            "s-1",
            "40001,40002",
            "--",
            "bun.exe",
            "cli.js",
        ]
    );
    let eins = starter_argv(Path::new(KIND), "n", "o", "s", &[7], &[]);
    assert_eq!(eins[7], "7");
    assert_eq!(eins.last().map(String::as_str), Some("--"));
}

#[test]
fn the_base_names_the_session_port() {
    assert_eq!(basis(40001), "http://127.0.0.1:40001/v1");
}

#[test]
fn the_provider_file_of_pi_names_the_session_port_and_not_the_unix_port() {
    let t = pi_anbieter("qwen3:8b", true, 40001).expect("value of the test");
    assert!(
        t.contains("\"baseUrl\":\"http://127.0.0.1:40001/v1\""),
        "{t}"
    );
    assert!(!t.contains("11434"), "{t}");
    assert_eq!(
        t,
        crate::harness::pi_anbieter("qwen3:8b", true)
            .replace("11434", "40001")
            .replace("wb-ohne-schluessel", "$OPENAI_API_KEY")
    );
    assert!(
        pi_anbieter("qwen3:8b", false, 40001)
            .expect("value of the test")
            .len()
            < t.len()
    );
}

#[test]
fn the_configuration_of_opencode_names_the_session_port_without_a_final_lf() {
    let t = opencode_konfig("qwen3:8b", Some("low"), 40001, SCHEIN, &such())
        .expect("value of the test");
    assert!(
        t.contains("\"baseURL\":\"http://127.0.0.1:40001/v1\""),
        "{t}"
    );
    assert!(t.contains("\"reasoningEffort\":\"low\""), "{t}");
    assert!(!t.contains("11434") && !t.ends_with('\n'), "{t}");
    assert_eq!(
        t,
        crate::harness::opencode_konfig_befehl("qwen3:8b", Some("low"), Some(&such()))
            .trim_end()
            .replace("11434", "40001")
            .replace(
                "\"baseURL\":\"http://127.0.0.1:40001/v1\"",
                &format!("\"baseURL\":\"http://127.0.0.1:40001/v1\",\"apiKey\":\"{SCHEIN}\"")
            )
    );
}

#[test]
fn the_entry_of_the_search_keeps_the_base_address_and_its_entry_exactly_once() {
    // the Unix form with the entry `mcp` (a program path of Unix and one of Windows): both replacements of the form of
    // Windows still find their place exactly once, and the entry comes through unchanged
    for such in [
        "/usr/lib/werkbank/such-mcp",
        r"C:\Program Files\Werkbank\bin\such-mcp.exe",
    ] {
        let unix = crate::harness::opencode_konfig("qwen3:8b", Some("low"), Some(Path::new(such)));
        assert_eq!(
            unix.matches(crate::harness::LOKAL_BASIS).count(),
            1,
            "{unix}"
        );
        assert_eq!(unix.matches("\"baseURL\"").count(), 1, "{unix}");
        let mit = mit_basis(unix.trim_end(), 40001).expect("base address once");
        let eintrag = format!("\"baseURL\":\"{}\"", basis(40001));
        let t = einmal_ersetzen(
            &mit,
            &eintrag,
            &format!("{eintrag},\"apiKey\":\"{SCHEIN}\""),
        )
        .expect("entry once");
        assert!(
            t.contains(&format!("{eintrag},\"apiKey\":\"{SCHEIN}\"")),
            "{t}"
        );
        let wert: serde_json::Value = serde_json::from_str(&t).expect("JSON");
        assert_eq!(
            wert["mcp"]["such-mcp"]["command"],
            serde_json::json!([such])
        );
        assert_eq!(wert["mcp"].as_object().map(serde_json::Map::len), Some(1));
    }
}

#[test]
fn a_model_that_names_the_base_itself_has_no_configuration() {
    let m = crate::harness::LOKAL_BASIS;
    assert_eq!(pi_anbieter(m, false, 40001), None);
    assert_eq!(opencode_konfig(m, None, 40001, SCHEIN, &such()), None);
    let ordner = [];
    assert_eq!(
        umgebung(
            "opencode",
            &orte(&ordner),
            40001,
            m,
            None,
            Some(OC_KONFIG),
            Some(&such()),
            SCHEIN,
            None
        ),
        None
    );
}

#[test]
fn the_environment_of_pi_is_exactly_the_list() {
    let ordner = [
        r"C:\Program Files\Werkbank\bin".to_owned(),
        r"C:\Werkzeuge".to_owned(),
    ];
    let v = umgebung(
        "pi",
        &orte(&ordner),
        40001,
        "m",
        None,
        Some(r"C:\pi"),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    let namen: Vec<&str> = v.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        namen,
        [
            "PATH",
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "HOMEDRIVE",
            "HOMEPATH",
            "NoDefaultCurrentDirectoryInExePath",
            "PI_CODING_AGENT_DIR",
            "PI_OFFLINE",
            "PI_TELEMETRY",
            "XDG_CONFIG_HOME",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
        ]
    );
    assert_eq!(
        wert(&v, "PATH"),
        Some(
            r"C:\Program Files\Werkbank\lib\rg;C:\Program Files\Werkbank\bin;C:\Werkzeuge;C:\Windows\System32;C:\Windows\System32\WindowsPowerShell\v1.0"
        )
    );
    assert_eq!(wert(&v, "SystemRoot"), Some(r"C:\Windows"));
    let temp = format!(r"{AC}\Temp");
    assert_eq!(wert(&v, "TEMP"), Some(temp.as_str()));
    assert_eq!(wert(&v, "TMP"), Some(temp.as_str()));
    assert_eq!(wert(&v, "USERPROFILE"), Some(AC));
    let roaming = format!(r"{AC}\Roaming");
    assert_eq!(wert(&v, "APPDATA"), Some(roaming.as_str()));
    assert_eq!(wert(&v, "LOCALAPPDATA"), Some(r"C:\Users\p\AppData\Local"));
    assert_eq!(wert(&v, "HOMEDRIVE"), Some("C:"));
    assert_eq!(wert(&v, "HOMEPATH"), Some(&AC[2..]));
    // B3: no program of the working folder for a bare name
    assert_eq!(wert(&v, "NoDefaultCurrentDirectoryInExePath"), Some("1"));
    assert_eq!(wert(&v, "PI_CODING_AGENT_DIR"), Some(r"C:\pi"));
    assert_eq!(wert(&v, "PI_OFFLINE"), Some("1"));
    // the same values as under Unix
    assert_eq!(wert(&v, "PI_TELEMETRY"), Some("0"));
    // the second layer against the global `bunfig.toml`: the read-only folder of pi
    assert_eq!(wert(&v, "XDG_CONFIG_HOME"), Some(r"C:\pi"));
    for (n, w) in einschluss::PI_UMGEBUNG {
        assert_eq!(wert(&v, n), Some(w), "{n}");
    }
}

/// B3: the name of the variable is the one Windows reads (`NeedCurrentDirectoryForExePathW`), with any value; both harnesses
/// of Windows get it.
#[test]
fn no_harness_finds_a_bare_program_name_in_its_working_folder() {
    assert_eq!(
        KEIN_ARBEITSORDNER_IM_PFAD,
        ("NoDefaultCurrentDirectoryInExePath", "1")
    );
    let ordner = [];
    for h in ["pi", "opencode"] {
        let v = umgebung(
            h,
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(r"C:\pi"),
            Some(&such()),
            SCHEIN,
            None,
        )
        .expect("value of the test");
        assert_eq!(
            v.iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case("NoDefaultCurrentDirectoryInExePath"))
                .count(),
            1,
            "{h}"
        );
    }
}

/// (a) The folder of `rg.exe` of the product is the first entry of `PATH` for both harnesses of Windows, before the program
/// folders of the enclosure file; its place hangs off the product folder of the own program.
#[test]
fn the_path_of_the_container_begins_with_the_rg_of_the_product() {
    assert_eq!(
        rg_ordner(r"C:\Program Files\Werkbank\bin\werkbank-lauf.exe").as_deref(),
        Some(RG)
    );
    assert_eq!(rg_ordner("werkbank-lauf.exe"), None);
    let ordner = [r"C:\Werkzeuge".to_owned()];
    for h in ["pi", "opencode"] {
        let v = umgebung(
            h,
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(OC_KONFIG),
            Some(&such()),
            SCHEIN,
            None,
        )
        .expect("value of the test");
        let path = wert(&v, "PATH").expect("PATH");
        assert_eq!(path.split(';').next(), Some(RG), "{h}: {path}");
        assert_eq!(path.matches(RG).count(), 1, "{h}: {path}");
    }
}

/// (b) `opencode` gets `XDG_CACHE_HOME` on the empty folder `cache` of its `konfig`, and no environment without `konfig`;
/// `pi` gets no `XDG_CACHE_HOME`.
#[test]
fn the_cache_of_opencode_is_the_empty_read_only_folder_in_konfig() {
    assert_eq!(
        crate::harness::OPENCODE_KONFIGSCHUTZ.leere_ordner,
        [("cache", "XDG_CACHE_HOME")]
    );
    assert_eq!(
        crate::harness::konfigschutz("opencode"),
        Some(&crate::harness::OPENCODE_KONFIGSCHUTZ)
    );
    let ordner = [];
    let v = umgebung(
        "opencode",
        &orte(&ordner),
        40001,
        "m",
        None,
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    assert_eq!(wert(&v, "XDG_CACHE_HOME"), Some(r"C:\oc\cache"));
    assert_eq!(
        umgebung(
            "opencode",
            &orte(&ordner),
            40001,
            "m",
            None,
            None,
            Some(&such()),
            SCHEIN,
            None,
        ),
        None
    );
    let pi = umgebung(
        "pi",
        &orte(&ordner),
        40001,
        "m",
        None,
        Some(r"C:\pi"),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    assert_eq!(wert(&pi, "XDG_CACHE_HOME"), None);
}

#[test]
fn the_environment_of_opencode_carries_its_configuration_and_no_update() {
    let ordner = [];
    let v = umgebung(
        "opencode",
        &orte(&ordner),
        40001,
        "m",
        Some("low"),
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    assert_eq!(
        wert(&v, "OPENCODE_CONFIG_CONTENT"),
        opencode_konfig("m", Some("low"), 40001, SCHEIN, &such()).as_deref()
    );
    assert_eq!(wert(&v, "OPENCODE_DISABLE_AUTOUPDATE"), Some("1"));
    assert_eq!(wert(&v, "OPENCODE_DISABLE_MODELS_FETCH"), Some("1"));
    assert_eq!(wert(&v, "PI_CODING_AGENT_DIR"), None);
    assert_eq!(wert(&v, "PI_OFFLINE"), None);
    assert_eq!(wert(&v, "PI_TELEMETRY"), None);
    // its folder of configuration is the read-only `konfig`, not the folder of the container
    assert_eq!(wert(&v, "XDG_CONFIG_HOME"), Some(OC_KONFIG));
    assert_eq!(
        wert(&v, "PATH"),
        Some(
            r"C:\Program Files\Werkbank\lib\rg;C:\Windows\System32;C:\Windows\System32\WindowsPowerShell\v1.0"
        )
    );
    assert_eq!(wert(&v, "NoDefaultCurrentDirectoryInExePath"), Some("1"));
    // the second layer against an rg.exe of the agent in the cache: the empty read-only folder in konfig
    assert_eq!(wert(&v, "XDG_CACHE_HOME"), Some(r"C:\oc\cache"));
    assert_eq!(v.len(), 19);
    // without `konfig` opencode has no environment: it would read the folder of the container
    assert_eq!(
        umgebung(
            "opencode",
            &orte(&ordner),
            40001,
            "m",
            Some("low"),
            None,
            Some(&such()),
            SCHEIN,
            None
        ),
        None
    );
}

#[test]
fn no_environment_without_a_form() {
    let ordner = [];
    let o = orte(&ordner);
    assert_eq!(
        umgebung("pi", &o, 1, "m", None, None, Some(&such()), SCHEIN, None),
        None
    );
    assert_eq!(
        umgebung(
            "copilot",
            &o,
            1,
            "m",
            None,
            Some("x"),
            Some(&such()),
            SCHEIN,
            None
        ),
        None
    );
    for c in [r"\\server\ac", r"C:", r"CC\x", r"C:x\y", "", "C"] {
        let o = Orte {
            container: c,
            ..orte(&ordner)
        };
        assert_eq!(
            umgebung(
                "pi",
                &o,
                1,
                "m",
                None,
                Some("x"),
                Some(&such()),
                SCHEIN,
                None
            ),
            None,
            "{c}"
        );
    }
}

#[test]
fn no_variable_names_access_data_or_the_agent_socket_but_the_ticket() {
    // contract windows-einschluss, "Umgebung des Agenten": every variable with access data is missing but the ticket
    let ordner = [];
    for h in ["pi", "opencode"] {
        let v = umgebung(
            h,
            &orte(&ordner),
            1,
            "m",
            None,
            Some("x"),
            Some(&such()),
            SCHEIN,
            None,
        )
        .expect("value of the test");
        let mut schein = Vec::new();
        for (n, w) in &v {
            let gross = n.to_ascii_uppercase();
            assert!(!gross.contains("SSH") && !gross.contains("SECRET"), "{n}");
            if gross.contains("KEY") || gross.contains("TOKEN") {
                assert_eq!(w, SCHEIN, "{n}");
                schein.push(n.as_str());
            }
        }
        assert_eq!(
            schein,
            [
                "ANTHROPIC_AUTH_TOKEN",
                "ANTHROPIC_API_KEY",
                "OPENAI_API_KEY"
            ],
            "{h}"
        );
    }
}

#[test]
fn each_harness_gets_the_ticket_of_the_run_and_no_other_value_carries_it() {
    let ordner = [];
    let pi = umgebung(
        "pi",
        &orte(&ordner),
        1,
        "m",
        None,
        Some("x"),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    for (n, w) in &pi {
        let ist_schein = [
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
        ]
        .contains(&n.as_str());
        assert_eq!(w.contains("wbs_"), ist_schein, "{n}");
    }
    let oc = umgebung(
        "opencode",
        &orte(&ordner),
        1,
        "m",
        None,
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    for (n, w) in &oc {
        let ist_schein = [
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
            "OPENCODE_CONFIG_CONTENT",
        ]
        .contains(&n.as_str());
        assert_eq!(w.contains(SCHEIN), ist_schein, "{n}");
    }
    let konfig = wert(&oc, "OPENCODE_CONFIG_CONTENT").expect("configuration");
    let wert: serde_json::Value = serde_json::from_str(konfig).expect("JSON");
    assert_eq!(
        wert["provider"]["wb-lokal"]["options"]["apiKey"].as_str(),
        Some(SCHEIN)
    );
    assert_eq!(
        wert["provider"]["wb-lokal"]["options"]["baseURL"].as_str(),
        Some("http://127.0.0.1:1/v1")
    );
}

#[test]
fn a_ticket_out_of_form_gives_no_environment_and_no_configuration() {
    let ordner = [];
    for schein in [
        "",
        "wbs_kurz",
        &SCHEIN[1..],
        format!("{SCHEIN}A").as_str(),
        "wbs_\"}",
    ] {
        for h in ["pi", "opencode"] {
            assert_eq!(
                umgebung(
                    h,
                    &orte(&ordner),
                    1,
                    "m",
                    None,
                    Some("x"),
                    Some(&such()),
                    schein,
                    None
                ),
                None,
                "{h} {schein}"
            );
        }
        assert_eq!(
            opencode_konfig("m", None, 1, schein, &such()),
            None,
            "{schein}"
        );
    }
}

#[test]
fn the_provider_file_of_pi_names_the_variable_and_never_the_ticket() {
    for denkt in [false, true] {
        let t = pi_anbieter("qwen3:8b", denkt, 40001).expect("value of the test");
        let wert: serde_json::Value = serde_json::from_str(&t).expect("JSON");
        assert_eq!(
            wert["providers"]["wb-lokal"]["apiKey"].as_str(),
            Some("$OPENAI_API_KEY")
        );
        assert!(
            !t.contains("wbs_") && !t.contains("wb-ohne-schluessel"),
            "{t}"
        );
    }
}

#[test]
fn no_argv_carries_the_ticket() {
    for h in ["pi", "opencode", "copilot"] {
        let argv = agent_argv(&agent(h, Some("low"))).expect("argv");
        let starter = starter_argv(Path::new(KIND), "wb.0", r"C:\w", "s1", &[40001], &argv);
        assert!(!starter.iter().any(|a| a.contains("wbs_")), "{starter:?}");
        let zeile = crate::harness::zeile(h, "m", Some("low"), "lokal", "s1", &argv).to_string();
        assert!(!zeile.contains("wbs_"), "{zeile}");
    }
}

/// A stand-in of the system: every call goes into `spur`.
struct Starter {
    spur: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    startet: bool,
    code: Option<i32>,
    marke: bool,
}

impl StarterSystem for Starter {
    type Starter = &'static str;

    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        marke: Option<&str>,
    ) -> Option<&'static str> {
        let namen: Vec<&str> = umgebung.iter().map(|(n, _)| n.as_str()).collect();
        self.spur.borrow_mut().push(format!(
            "starten {} in {} | {}{}",
            argv.join(" "),
            ordner.display(),
            namen.join(","),
            marke.map_or_else(String::new, |w| format!(" | kanal {w}"))
        ));
        self.startet.then_some("starter")
    }

    fn starter_warten(&self, starter: &'static str) -> Option<i32> {
        self.spur.borrow_mut().push(format!("warten {starter}"));
        self.code
    }

    fn marke_abwarten(&self, pfad: &Path, wert: &str, frist: std::time::Duration) -> bool {
        self.spur.borrow_mut().push(format!(
            "marke {} {wert} {}s",
            pfad.display(),
            frist.as_secs()
        ));
        self.marke
    }

    fn starter_beenden(&self, starter: &mut &'static str) {
        self.spur.borrow_mut().push(format!("beenden {starter}"));
    }
}

/// The control pipe of the platform service: each request goes into `spur`; it answers from the `antworten` in turn and
/// then not at all.
struct Steuer {
    spur: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    antworten: Vec<bool>,
}

impl crate::ablauf_win::steuer::Steuerweg for Steuer {
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
        self.spur
            .borrow_mut()
            .push(format!("steuer {}", String::from_utf8_lossy(zeile)));
        let ok = !self.antworten.is_empty() && self.antworten.remove(0);
        ok.then(|| br#"{"ok":true}"#.to_vec())
    }
}

struct Klient(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl crate::ablauf_win::Meldeweg for Klient {
    fn schreiben(&mut self, zeile: &[u8]) {
        self.0
            .borrow_mut()
            .push(format!("melden {}", String::from_utf8_lossy(zeile)));
    }

    /// The service of the test gives its receipt at once.
    fn lesen(
        &mut self,
        puffer: &mut [u8],
        _frist: std::time::Duration,
    ) -> crate::meldezeile::Gelesen {
        self.0.borrow_mut().push("quittung".to_owned());
        let q = crate::meldezeile::QUITTUNG;
        let n = q.len().min(puffer.len());
        puffer[..n].copy_from_slice(&q[..n]);
        crate::meldezeile::Gelesen::Daten(n)
    }
}

impl Drop for Klient {
    fn drop(&mut self) {
        self.0.borrow_mut().push("zu".to_owned());
    }
}

fn uebergabe(startet: bool, code: Option<i32>, mit_meldung: bool) -> (Ende, Vec<String>) {
    mit_probe(startet, code, mit_meldung, None)
}

/// [`mit_probe`] without its trace, with the second value of [`uebergeben`] (no process of the job can live any more).
fn job_leer(startet: bool, code: Option<i32>, probe: Option<(bool, Vec<bool>)>) -> (Ende, bool) {
    let (ende, leer, _) = mit_probe_ganz(startet, code, false, probe);
    (ende, leer)
}

/// The values of the mark of the tests.
const WERT: &str = "0123456789abcdef0123456789abcdef";
const MARKE_PFAD: &str = r"C:\c\Temp\wb-gate-0123456789abcdef0123456789abcdef";

/// The handover; with `probe` (`marke` there, answers of the platform service) also the wait for the mark of loading.
fn mit_probe(
    startet: bool,
    code: Option<i32>,
    mit_meldung: bool,
    probe: Option<(bool, Vec<bool>)>,
) -> (Ende, Vec<String>) {
    let (ende, _, spur) = mit_probe_ganz(startet, code, mit_meldung, probe);
    (ende, spur)
}

/// [`mit_probe`] with the second value of [`uebergeben`].
fn mit_probe_ganz(
    startet: bool,
    code: Option<i32>,
    mit_meldung: bool,
    probe: Option<(bool, Vec<bool>)>,
) -> (Ende, bool, Vec<String>) {
    let spur = std::rc::Rc::default();
    let (marke_da, antworten) = probe.clone().unwrap_or_default();
    let sys = Starter {
        spur: std::rc::Rc::clone(&spur),
        startet,
        code,
        marke: marke_da,
    };
    let mut steuer = Steuer {
        spur: std::rc::Rc::clone(&spur),
        antworten,
    };
    let marke = Marke {
        pfad: MARKE_PFAD.to_owned(),
        wert: WERT.to_owned(),
        sitzung: "s-1".to_owned(),
    };
    let ladeprobe = probe.map(|_| Ladeprobe {
        marke: &marke,
        steuer: &mut steuer,
    });
    let argv = ["k.exe".to_owned(), "--starter".to_owned()];
    let umgebung = [("PATH".to_owned(), "x".to_owned())];
    let klient = mit_meldung.then(|| Klient(std::rc::Rc::clone(&spur)));
    let (ende, leer) = uebergeben(
        &sys,
        &argv,
        Path::new(r"C:\w"),
        &umgebung,
        klient,
        ladeprobe,
    );
    let s = spur.borrow().clone();
    (ende, leer, s)
}

/// Whether no process of the job of the run can live any more after the handover: without a starter, and after every code of
/// the starter but 125; not after 125, not for a starter without a code, not without the mark of loading.
#[test]
fn the_job_counts_as_empty_only_without_a_starter_or_after_a_code_other_than_125() {
    use crate::fehler::Fehler;
    assert_eq!(
        job_leer(false, Some(0), None),
        (Ende::Fehler(Fehler::HarnessFehlt), true)
    );
    assert_eq!(
        job_leer(false, Some(0), Some((true, vec![true]))),
        (Ende::Fehler(Fehler::HarnessFehlt), true)
    );
    for c in [0, 1, 69, 124, 126, 255, -1] {
        assert_eq!(job_leer(true, Some(c), None), (Ende::Agent(c), true), "{c}");
        assert_eq!(
            job_leer(true, Some(c), Some((true, vec![true]))),
            (Ende::Agent(c), true),
            "{c}"
        );
    }
    assert_eq!(job_leer(true, Some(125), None), (Ende::Agent(125), false));
    assert_eq!(
        job_leer(true, None, None),
        (Ende::Fehler(Fehler::Intern), false)
    );
    assert_eq!(
        job_leer(true, Some(0), Some((false, vec![true]))),
        (Ende::Fehler(Fehler::HarnessFehlt), false)
    );
    assert_eq!(STARTER_EINSCHLUSS, 125);
}

#[test]
fn with_the_mark_of_pi_laeuft_goes_only_after_it_and_the_service_hears_nothing_else() {
    let (ende, spur) = mit_probe(true, Some(5), true, Some((true, vec![true])));
    assert_eq!(ende, Ende::Agent(5));
    assert_eq!(
        spur,
        [
            format!("starten k.exe --starter in C:\\w | PATH | kanal {WERT}").as_str(),
            format!("marke {MARKE_PFAD} {WERT} 10s").as_str(),
            "melden laeuft\n",
            "zu",
            "warten starter",
        ]
    );
    assert_eq!(MARKE_FRIST, std::time::Duration::from_secs(10));
}

#[test]
fn without_the_mark_of_pi_the_run_ends_at_the_service_then_the_starter_and_the_start_with_69() {
    let (ende, spur) = mit_probe(true, Some(0), true, Some((false, vec![true])));
    assert_eq!(ende, Ende::Fehler(crate::fehler::Fehler::HarnessFehlt));
    assert_eq!(
        spur,
        [
            format!("starten k.exe --starter in C:\\w | PATH | kanal {WERT}").as_str(),
            format!("marke {MARKE_PFAD} {WERT} 10s").as_str(),
            r#"steuer {"op":"lauf_ende","sitzung":"s-1"}"#,
            "beenden starter",
            "warten starter",
            "melden 69 lauf.harness_fehlt\n",
            "quittung",
            "zu",
        ]
    );
}

#[test]
fn a_service_that_does_not_answer_is_asked_three_times_and_the_start_still_ends_with_69() {
    for (antworten, mal) in [
        (vec![], 3),
        (vec![false, true], 2),
        (vec![false, false, false, true], 3),
    ] {
        let (ende, spur) = mit_probe(true, Some(0), false, Some((false, antworten)));
        assert_eq!(ende, Ende::Fehler(crate::fehler::Fehler::HarnessFehlt));
        let steuer: Vec<&String> = spur.iter().filter(|s| s.starts_with("steuer ")).collect();
        assert_eq!(steuer.len(), mal, "{spur:?}");
        assert_eq!(
            &spur[spur.len() - 2..],
            ["beenden starter", "warten starter"]
        );
    }
    assert_eq!(LAUF_ENDE_VERSUCHE, 3);
}

#[test]
fn without_a_starter_there_is_no_wait_for_a_mark() {
    let (ende, spur) = mit_probe(false, Some(0), true, Some((true, vec![true])));
    assert_eq!(ende, Ende::Fehler(crate::fehler::Fehler::HarnessFehlt));
    assert_eq!(
        spur,
        [
            format!("starten k.exe --starter in C:\\w | PATH | kanal {WERT}").as_str(),
            "melden 69 lauf.harness_fehlt\n",
            "quittung",
            "zu",
        ]
    );
}

#[test]
fn the_request_lauf_ende_has_the_form_of_the_control_pipe() {
    assert_eq!(
        lauf_ende_zeile("s-1"),
        r#"{"op":"lauf_ende","sitzung":"s-1"}"#
    );
    // the variable names the channel, never the value; the starter (contract `dienst`, section 21a) reads the same name
    assert_eq!(MARKE_VARIABLE, "WB_GATE_KANAL");
}

/// The preloader lies next to the shell in the product folder, and `bunfig.toml` loads exactly it, with `/` in the path.
#[test]
fn the_bunfig_of_pi_loads_the_preloader_next_to_the_shell() {
    let vorlader = pi_vorlader(Path::new(KIND)).expect("product folder");
    assert_eq!(
        vorlader,
        r"C:\Program Files\Werkbank\lib\gate\pi\wb-gate-vorlader.cjs"
    );
    let huelle = pi_huelle(Path::new(KIND)).expect("product folder");
    assert_eq!(eltern(&vorlader), eltern(&huelle));
    assert_eq!(
        pi_bunfig(&vorlader).as_deref(),
        Some("preload = [\"C:/Program Files/Werkbank/lib/gate/pi/wb-gate-vorlader.cjs\"]\n")
    );
    assert_eq!(PI_BUNFIG, crate::harness::PI_KONFIGSCHUTZ.dateien[0].0);
    for falsch in [
        "",
        "C:",
        "C:x.cjs",
        r"\\server\x.cjs",
        r"1:\x.cjs",
        "C:\\a\"b.cjs",
        "C:\\a/b.cjs",
        "C:\\a\nb.cjs",
    ] {
        assert_eq!(pi_bunfig(falsch), None, "{falsch:?}");
    }
    assert_eq!(pi_vorlader(Path::new("wb-dienst.exe")), None);
}

#[test]
fn the_starter_runs_then_laeuft_goes_to_the_service_and_the_connection_closes_before_the_wait() {
    let (ende, spur) = uebergabe(true, Some(3), true);
    assert_eq!(ende, Ende::Agent(3));
    assert_eq!(
        spur,
        [
            "starten k.exe --starter in C:\\w | PATH",
            "melden laeuft\n",
            "zu",
            "warten starter",
        ]
    );
    assert_eq!(LAEUFT, b"laeuft\n");
}

#[test]
fn the_exit_code_of_the_starter_is_the_end_also_zero_and_large_ones() {
    for c in [0, 1, 69, 255, 256, -1] {
        assert_eq!(uebergabe(true, Some(c), false).0, Ende::Agent(c));
    }
}

#[test]
fn without_a_report_nothing_is_written() {
    let (ende, spur) = uebergabe(true, Some(0), false);
    assert_eq!(ende, Ende::Agent(0));
    assert_eq!(
        spur,
        ["starten k.exe --starter in C:\\w | PATH", "warten starter"]
    );
}

#[test]
fn a_starter_that_does_not_start_ends_with_69_and_its_line_and_without_a_wait() {
    let (ende, spur) = uebergabe(false, Some(0), true);
    assert_eq!(ende, Ende::Fehler(crate::fehler::Fehler::HarnessFehlt));
    assert_eq!(
        spur,
        [
            "starten k.exe --starter in C:\\w | PATH",
            "melden 69 lauf.harness_fehlt\n",
            "quittung",
            "zu",
        ]
    );
    assert_eq!(
        uebergabe(false, None, false),
        (
            Ende::Fehler(crate::fehler::Fehler::HarnessFehlt),
            vec!["starten k.exe --starter in C:\\w | PATH".to_owned()]
        )
    );
}

#[test]
fn a_starter_without_a_code_is_70() {
    let (ende, spur) = uebergabe(true, None, true);
    assert_eq!(ende, Ende::Fehler(crate::fehler::Fehler::Intern));
    assert_eq!(crate::fehler::Fehler::Intern.exitcode(), 70);
    assert_eq!(spur.last().map(String::as_str), Some("warten starter"));
}

/// The exit of a cloud route: the harness gets the proxy with the ticket on the port of the exit and the copy of the CA, and no
/// `HTTP_PROXY`; without the exit none of them.
#[test]
fn the_exit_gives_the_proxy_with_the_ticket_and_the_copy_of_the_ca() {
    let ordner = [];
    let kopie = format!(r"{AC}\wb-ca-s1.pem");
    let ausgang = Ausgang {
        port: 41002,
        ca_kopie: &kopie,
    };
    let mit = umgebung(
        "opencode",
        &orte(&ordner),
        41002,
        "m",
        None,
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        Some(&ausgang),
    )
    .expect("value of the test");
    let proxy_soll = format!("http://wb:{SCHEIN}@127.0.0.1:41002");
    assert_eq!(wert(&mit, "HTTPS_PROXY"), Some(proxy_soll.as_str()));
    assert_eq!(wert(&mit, "NODE_EXTRA_CA_CERTS"), Some(kopie.as_str()));
    assert_eq!(proxy(SCHEIN, 41002), proxy_soll);
    let ohne = umgebung(
        "opencode",
        &orte(&ordner),
        41002,
        "m",
        None,
        Some(OC_KONFIG),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test");
    for v in [&mit, &ohne] {
        assert!(
            !v.iter().any(|(n, _)| n.eq_ignore_ascii_case("HTTP_PROXY")
                || n.eq_ignore_ascii_case("ALL_PROXY")),
            "{:?}",
            v.iter().map(|(n, _)| n).collect::<Vec<_>>()
        );
    }
    for n in ["HTTPS_PROXY", "NODE_EXTRA_CA_CERTS"] {
        assert_eq!(wert(&ohne, n), None, "{n}");
    }
    // the exit adds exactly these two variables, the rest stays as it is
    assert_eq!(mit.len(), ohne.len() + 2);
    assert_eq!(mit[..ohne.len()], ohne[..]);
}

const COPILOT: &str = r"C:\Program Files\Werkbank\lib\copilot\copilot.exe";

/// copilot under Windows: the Unix form without the MCP file and without a tool option; the option against the built-in MCP
/// servers stays, and the effort goes where the Unix form puts it. Since 16.12.2026 `--excluded-tools` with the built-in tools
/// stands at the end (alt: the argv ended after `--disable-builtin-mcps`).
#[test]
fn copilot_starts_without_an_mcp_file_and_without_tools() {
    let mut a = agent("copilot", None);
    a.programm = Path::new(COPILOT);
    assert_eq!(
        agent_argv(&a).expect("value of the test"),
        mit_ausschluss(&[COPILOT, "--model", "qwen3:8b", "--disable-builtin-mcps"])
    );
    for effort in [None, Some("high")] {
        let mut a = agent("copilot", effort);
        a.programm = Path::new(COPILOT);
        let v = agent_argv(&a).expect("value of the test");
        let unix = crate::harness::argv(
            "copilot",
            Path::new(COPILOT),
            "qwen3:8b",
            Path::new(""),
            &[],
            effort,
            &[],
        );
        let i = unix
            .iter()
            .position(|x| x == MCP_OPTION)
            .expect("MCP option");
        let mut soll = unix.clone();
        soll.drain(i..i + 2);
        soll.push(AUSSCHLUSS_OPTION.to_owned());
        soll.extend(COPILOT_EINGEBAUTE_WERKZEUGE.map(str::to_owned));
        assert_eq!(v, soll, "{effort:?}");
        assert!(
            !v.iter()
                .any(|x| x == MCP_OPTION || x.starts_with('@') || x.starts_with("--allow")),
            "{v:?}"
        );
    }
    // a model `auto` keeps its tier
    let mut a = agent("copilot", None);
    a.programm = Path::new(COPILOT);
    a.modell = "auto";
    assert_eq!(
        agent_argv(&a).expect("value of the test"),
        mit_ausschluss(&[
            COPILOT,
            "--model",
            "auto",
            "--auto-tier",
            "efficiency",
            "--disable-builtin-mcps"
        ])
    );
}

/// `argv` with `--excluded-tools` and the built-in tools of copilot at its end (decision of the orchestrator, 16.12.2026).
fn mit_ausschluss(argv: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = argv.iter().map(|x| (*x).to_owned()).collect();
    v.push(AUSSCHLUSS_OPTION.to_owned());
    v.extend(COPILOT_EINGEBAUTE_WERKZEUGE.map(str::to_owned));
    v
}

/// copilot under Windows takes the proxy of the exit with the ticket and the copy of the CA, and no variable of a key: not the
/// ticket in a variable of its own, no `HTTP_PROXY`, no token. Without the exit it has no environment.
#[test]
fn copilot_gets_the_exit_and_no_key() {
    let ordner = [];
    let kopie = format!(r"{AC}\wb-ca-s1.pem");
    let ausgang = Ausgang {
        port: 41002,
        ca_kopie: &kopie,
    };
    let v = umgebung(
        "copilot",
        &orte(&ordner),
        41002,
        "m",
        None,
        None,
        Some(&such()),
        SCHEIN,
        Some(&ausgang),
    )
    .expect("value of the test");
    let namen: Vec<&str> = v.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        namen,
        [
            "PATH",
            "SystemRoot",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "HOMEDRIVE",
            "HOMEPATH",
            // in the environment of every harness under Windows (contract start, "pi unter Windows", point 9)
            "NoDefaultCurrentDirectoryInExePath",
            "COPILOT_GITHUB_TOKEN",
            // since 17.12.2026 (finding 2 (a) of the review of 16.12.2026; alt: not in the list)
            "COPILOT_AUTO_UPDATE",
            "HTTPS_PROXY",
            "NODE_EXTRA_CA_CERTS",
        ]
    );
    assert_eq!(wert(&v, "NoDefaultCurrentDirectoryInExePath"), Some("1"));
    // the same placeholder as under Unix, no second value; it is no key, and no automatic update
    assert_eq!(
        wert(&v, "COPILOT_GITHUB_TOKEN"),
        Some(einschluss::COPILOT_PLATZHALTER)
    );
    assert_eq!(wert(&v, "COPILOT_AUTO_UPDATE"), Some("false"));
    for (n, w) in &v {
        assert_eq!(w.contains("wbs_"), n == "HTTPS_PROXY", "{n}");
    }
    assert_eq!(
        umgebung(
            "copilot",
            &orte(&ordner),
            41002,
            "m",
            None,
            None,
            Some(&such()),
            SCHEIN,
            None,
        ),
        None
    );
    // a ticket out of form gives no environment, also with the exit
    assert_eq!(
        umgebung(
            "copilot",
            &orte(&ordner),
            41002,
            "m",
            None,
            None,
            None,
            "wbs_kurz",
            Some(&ausgang),
        ),
        None
    );
}

/// The marker of the inner run of [`no_inherited_value_of_the_folder_of_pi_reaches_the_starter`]: set, this test program
/// plays the program `lauf` with an inherited environment and starts `/usr/bin/env` as its starter.
#[cfg(unix)]
const INNEN: &str = "WB_TEST_STARTER_INNEN";

/// The environment of pi of the inner run, as `name=value`, sorted.
#[cfg(unix)]
fn pi_liste() -> Vec<(String, String)> {
    umgebung(
        "pi",
        &orte(&[]),
        40001,
        "m",
        None,
        Some(r"C:\pi"),
        Some(&such()),
        SCHEIN,
        None,
    )
    .expect("value of the test")
}

/// The inner run: without [`INNEN`] it ends at once. With `mit` it starts the starter as the program does
/// ([`starter_befehl`]), with `ohne` the same start without the empty environment (counter-probe). The environment the
/// child sees goes to the standard output between two marks, past the capture of the test.
#[cfg(unix)]
#[test]
fn starter_innen() {
    use std::io::Write;
    let Some(art) = std::env::var_os(INNEN) else {
        return;
    };
    let liste = pi_liste();
    let argv = ["/usr/bin/env".to_owned()];
    let mut befehl = if art == "mit" {
        starter_befehl(&argv, Path::new("/"), &liste).expect("command")
    } else {
        let mut c = std::process::Command::new(&argv[0]);
        c.current_dir("/").envs(liste.iter().map(|(n, w)| (n, w)));
        c
    };
    let aus = befehl.output().expect("env");
    let mut text = b"<<umgebung\n".to_vec();
    text.extend(aus.stdout);
    text.extend(b"umgebung>>\n");
    std::io::stdout().write_all(&text).expect("output");
}

/// No inherited value reaches the starter under Windows (contract windows-einschluss, "Umgebung des Agenten"): the program
/// runs with an inherited `PI_CODING_AGENT_DIR`, `OPENCODE_CONFIG_DIR` and a foreign variable, and the child sees exactly
/// the list of pi, with its own `PI_CODING_AGENT_DIR`. Counter-probe: without the empty environment the inherited
/// variables arrive. The child is `/usr/bin/env`; the start is the same function as under Windows.
#[cfg(unix)]
#[test]
fn no_inherited_value_of_the_folder_of_pi_reaches_the_starter() {
    let lauf = |art: &str| -> Vec<String> {
        let aus = std::process::Command::new(std::env::current_exe().expect("test program"))
            .args([
                "--exact",
                "ablauf_win::uebergabe::tests::starter_innen",
                "--test-threads=1",
            ])
            .env(INNEN, art)
            .env("PI_CODING_AGENT_DIR", "/srv/fremd/agent")
            .env("OPENCODE_CONFIG_DIR", "/srv/fremd")
            .env("GEHEIM_X", "1")
            .output()
            .expect("inner run");
        let text = String::from_utf8_lossy(&aus.stdout).into_owned();
        let innen = text
            .split("<<umgebung\n")
            .nth(1)
            .and_then(|t| t.split("umgebung>>").next())
            .unwrap_or_else(|| panic!("no answer of the inner run: {text}"));
        let mut zeilen: Vec<String> = innen.lines().map(str::to_owned).collect();
        zeilen.sort();
        zeilen
    };
    let mut soll: Vec<String> = pi_liste().iter().map(|(n, w)| format!("{n}={w}")).collect();
    soll.sort();
    let mit = lauf("mit");
    assert_eq!(mit, soll);
    assert!(
        mit.iter().any(|z| z == r"PI_CODING_AGENT_DIR=C:\pi"),
        "{mit:?}"
    );
    let ohne = lauf("ohne");
    assert!(
        ohne.iter().any(|z| z == "GEHEIM_X=1")
            && ohne.iter().any(|z| z == "OPENCODE_CONFIG_DIR=/srv/fremd"),
        "the case stayed green without the empty environment: {ohne:?}"
    );
}

/// The folder of rg hangs off the product folder of the own program, two parents up, as Bun hangs off `programme.kind`.
#[test]
fn the_rg_folder_is_lib_rg_of_the_product_folder_of_the_own_program() {
    assert_eq!(
        rg_ordner(r"C:\Program Files\Werkbank\bin\werkbank-lauf.exe").as_deref(),
        Some(r"C:\Program Files\Werkbank\lib\rg")
    );
    assert_eq!(
        rg_ordner(r"D:\W\bin\werkbank-lauf.exe").as_deref(),
        Some(r"D:\W\lib\rg")
    );
    for ohne in [
        r"C:\werkbank-lauf.exe",
        r"C:\bin\werkbank-lauf.exe",
        "werkbank-lauf.exe",
        r"bin\werkbank-lauf.exe",
        r"C:\W\bin\",
        "",
    ] {
        assert_eq!(rg_ordner(ohne), None, "{ohne}");
    }
}
