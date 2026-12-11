use super::*;

const KIND: &str = r"C:\Program Files\Werkbank\bin\wb-dienst.exe";
/// The ticket of the bytes 0 to 31 (`crate::schein`).
const SCHEIN: &str = "wbs_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const AC: &str = r"C:\Users\p\AppData\Local\Packages\wb.0123456789abcdef0123456789abcdef\AC";

fn orte(programmordner: &[String]) -> Orte<'_> {
    Orte {
        system: r"C:\Windows",
        container: AC,
        lokal: r"C:\Users\p\AppData\Local",
        programmordner,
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
            None,
            None,
            SCHEIN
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
            None,
            Some(&[]),
            SCHEIN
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
            SCHEIN
        ),
        umgebung(
            "pi",
            &orte(&ordner),
            40001,
            "m",
            None,
            Some(r"C:\pi"),
            Some(&such()),
            SCHEIN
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
        None,
        Some(&such()),
        SCHEIN,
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
    }
}

#[test]
fn pi_starts_with_bun_without_install_then_the_argv_of_the_unix_form() {
    let v = agent_argv(&agent("pi", Some("high"))).expect("value of the test");
    assert_eq!(
        v,
        [
            r"C:\Program Files\Werkbank\lib\bun\bun.exe",
            "--no-install",
            r"C:\Program Files\Werkbank\lib\pi\dist\bundle\cli.js",
            "--provider",
            "wb-lokal",
            "--model",
            "qwen3:8b",
            "--thinking",
            "high",
        ]
    );
    assert_eq!(BUN_OPTIONEN, ["--no-install"]);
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
    for h in ["copilot", "claude", "codex", ""] {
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
            None,
            Some(&such()),
            SCHEIN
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
            "PI_CODING_AGENT_DIR",
            "PI_OFFLINE",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
        ]
    );
    assert_eq!(
        wert(&v, "PATH"),
        Some(
            r"C:\Program Files\Werkbank\bin;C:\Werkzeuge;C:\Windows\System32;C:\Windows\System32\WindowsPowerShell\v1.0"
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
    assert_eq!(wert(&v, "PI_CODING_AGENT_DIR"), Some(r"C:\pi"));
    assert_eq!(wert(&v, "PI_OFFLINE"), Some("1"));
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
        Some(r"C:\pi"),
        Some(&such()),
        SCHEIN,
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
    assert_eq!(
        wert(&v, "PATH"),
        Some(r"C:\Windows\System32;C:\Windows\System32\WindowsPowerShell\v1.0")
    );
    assert_eq!(v.len(), 16);
}

#[test]
fn no_environment_without_a_form() {
    let ordner = [];
    let o = orte(&ordner);
    assert_eq!(
        umgebung("pi", &o, 1, "m", None, None, Some(&such()), SCHEIN),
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
            SCHEIN
        ),
        None
    );
    for c in [r"\\server\ac", r"C:", r"CC\x", r"C:x\y", "", "C"] {
        let o = Orte {
            container: c,
            ..orte(&ordner)
        };
        assert_eq!(
            umgebung("pi", &o, 1, "m", None, Some("x"), Some(&such()), SCHEIN),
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
        None,
        Some(&such()),
        SCHEIN,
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
                    schein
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
    for h in ["pi", "opencode"] {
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
}

impl StarterSystem for Starter {
    type Starter = &'static str;

    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
    ) -> Option<&'static str> {
        let namen: Vec<&str> = umgebung.iter().map(|(n, _)| n.as_str()).collect();
        self.spur.borrow_mut().push(format!(
            "starten {} in {} | {}",
            argv.join(" "),
            ordner.display(),
            namen.join(",")
        ));
        self.startet.then_some("starter")
    }

    fn starter_warten(&self, starter: &'static str) -> Option<i32> {
        self.spur.borrow_mut().push(format!("warten {starter}"));
        self.code
    }
}

struct Klient(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

impl crate::ablauf_win::Meldeweg for Klient {
    fn schreiben(&mut self, zeile: &[u8]) {
        self.0
            .borrow_mut()
            .push(format!("melden {}", String::from_utf8_lossy(zeile)));
    }
}

impl Drop for Klient {
    fn drop(&mut self) {
        self.0.borrow_mut().push("zu".to_owned());
    }
}

fn uebergabe(startet: bool, code: Option<i32>, mit_meldung: bool) -> (Ende, Vec<String>) {
    let spur = std::rc::Rc::default();
    let sys = Starter {
        spur: std::rc::Rc::clone(&spur),
        startet,
        code,
    };
    let argv = ["k.exe".to_owned(), "--starter".to_owned()];
    let umgebung = [("PATH".to_owned(), "x".to_owned())];
    let klient = mit_meldung.then(|| Klient(std::rc::Rc::clone(&spur)));
    let ende = uebergeben(&sys, &argv, Path::new(r"C:\w"), &umgebung, klient);
    let s = spur.borrow().clone();
    (ende, s)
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
