//! The start form of each harness (contract 1, harness table and "Startform"): the full argv and the configuration file
//! that "Lauf starten" writes outside and the enclosure binds read-only.

use std::path::Path;

use einstellungen::json::text_schreiben;

/// The provider of `pi` and of `opencode` (contract 1).
pub const PI_ANBIETER: &str = "wb-lokal";
/// The fixed text in place of a key in the provider file of `pi`; it is no key.
pub const PI_PLATZHALTER: &str = "wb-ohne-schluessel";
/// The guest point of the model path of the local route (E5).
pub const LOKAL_BASIS: &str = "http://127.0.0.1:11434/v1";

/// The state folder name of the harness below the home (one segment).
#[must_use]
pub fn zustand_name(harness: &str) -> &'static str {
    match harness {
        "pi" => ".pi",
        "copilot" => ".copilot",
        "opencode" => einschluss::OPENCODE_ZUSTAND,
        _ => ".claude",
    }
}

/// The place of the configuration file below the home, for the harnesses that have one.
#[must_use]
pub fn datei_ziel(harness: &str) -> Option<&'static str> {
    match harness {
        "pi" => Some(".pi/agent/models.json"),
        "copilot" => Some(".copilot/wb-mcp.json"),
        "opencode" => Some(".opencode-sitzung/config/opencode/opencode.json"),
        "claude" => Some(einschluss::CLAUDE_MCP_ZIEL),
        _ => None,
    }
}

/// Whether the effort of `harness` is an option of the start command. `opencode` takes it as an entry of its
/// configuration file instead ([`opencode_konfig`]): its interface has no option for it (measured with 1.19.5).
#[must_use]
pub fn effort_im_argv(harness: &str) -> bool {
    harness != "opencode"
}

/// The option of the effort of each harness (contract 1, "Startform mit Effort"), right after the model.
#[must_use]
pub fn effort_option(harness: &str) -> &'static str {
    match harness {
        "pi" => "--thinking",
        "copilot" => "--reasoning-effort",
        _ => "--effort",
    }
}

/// The option of a new start of version 2: the key the program chose (contract 1, "Optionen je Harness").
#[must_use]
pub fn neu_optionen(kennung: &str) -> Vec<String> {
    vec!["--session-id".to_owned(), kennung.to_owned()]
}

/// The option to continue the harness session `kennung` (column "Fortsetzen" of the harness table): `--resume <uuid>`
/// for `claude`, one element `--resume=<uuid>` for `copilot`, `--session <uuid>` for `pi`. `None` for a harness without
/// one, among them `opencode`: it takes no key of a new session from outside, and its `--continue` starts a new
/// session silently when there is none (measured with 1.19.5). Never `--session-id`, `--continue` or a fork.
#[must_use]
pub fn fortsetzen_optionen(harness: &str, kennung: &str) -> Option<Vec<String>> {
    match harness {
        "claude" => Some(vec!["--resume".to_owned(), kennung.to_owned()]),
        "copilot" => Some(vec![format!("--resume={kennung}")]),
        "pi" => Some(vec!["--session".to_owned(), kennung.to_owned()]),
        _ => None,
    }
}

/// The full argv of the harness. `programm` comes from the own configuration, `modell` from the checked start file
/// and stays one element. For `copilot` the list is the one of `start::copilot_argv` (model or `auto` with the
/// efficiency tier, the MCP file, one `--allow-tool` per value of the settings block `harness`), with the program path
/// in place of the bare name; an empty `modell` of `copilot` (a start without a model, contract 1, "copilot ohne Modell")
/// leaves out `--model`, and then `start::effort` gives no effort either; nor does it for the effort `weglassen` ("Effort
/// weglassen"), so the argv keeps `--model <modell>` without `--reasoning-effort`. An `effort` adds exactly one pair right after
/// the model; `sitzung` (the session option of version 2) stands at the end. `claude` gets its MCP file as the only source of
/// servers (`--strict-mcp-config`).
#[must_use]
pub fn argv(
    harness: &str,
    programm: &Path,
    modell: &str,
    heim: &Path,
    werkzeuge: &[einstellungen::Werkzeug],
    effort: Option<&str>,
    sitzung: &[String],
) -> Vec<String> {
    let pfad = programm.to_string_lossy().into_owned();
    let mut a = match harness {
        "pi" => [pfad.as_str(), "--provider", PI_ANBIETER, "--model", modell]
            .map(str::to_owned)
            .to_vec(),
        "copilot" => {
            let konfig = heim.join(".copilot/wb-mcp.json");
            let mut a = start::copilot_argv(modell, werkzeuge, &konfig.to_string_lossy());
            a[0] = pfad;
            a
        }
        "opencode" => vec![
            pfad,
            "--model".to_owned(),
            format!("{PI_ANBIETER}/{modell}"),
        ],
        "claude" => vec![
            pfad,
            "--model".to_owned(),
            modell.to_owned(),
            "--mcp-config".to_owned(),
            heim.join(einschluss::CLAUDE_MCP_ZIEL)
                .to_string_lossy()
                .into_owned(),
            "--strict-mcp-config".to_owned(),
        ],
        _ => [pfad.as_str(), "--model", modell]
            .map(str::to_owned)
            .to_vec(),
    };
    if let Some(e) = effort.filter(|_| effort_im_argv(harness)) {
        // the model is the element after `--model` in every form
        let nach = a
            .iter()
            .position(|x| x == "--model")
            .map_or(a.len(), |i| i + 2);
        a.splice(
            nach..nach,
            [effort_option(harness).to_owned(), e.to_owned()],
        );
    }
    a.extend_from_slice(sitzung);
    a
}

/// The excerpt of the argv of the harness for a log line: the name of the harness, every option name (`--x`, of
/// `--x=<wert>` only `--x`), and only the values of `--model` and of the effort option of the harness. Every other value
/// (paths, keys of a session, a prompt) is left out, so the line never carries a path with a user name. The model and the
/// effort come from the checked start file and settings (forms of contract 1 and 2).
#[must_use]
pub fn argv_auszug(harness: &str, argv: &[String]) -> String {
    let mut teile = vec![harness.to_owned()];
    let mut wert_folgt = false;
    for a in argv.iter().skip(1) {
        if wert_folgt {
            teile.push(a.clone());
            wert_folgt = false;
        } else if let Some(name) = a.strip_prefix("--") {
            let name = name.split('=').next().unwrap_or_default();
            teile.push(format!("--{name}"));
            wert_folgt = !a.contains('=')
                && (a == "--model" || (effort_im_argv(harness) && a == effort_option(harness)));
        }
    }
    teile.join(" ")
}

/// The action name of the log line of the hand-over (contract 5, section 6.9).
pub const ZEILE_AKTION: &str = "lauf.harness";

/// The object of the log line `lauf.harness` (contract 5, section 6.9) without `fassung`, `vorher` and `zeit`, which
/// `formate::kette::anhaengen_zeile` sets: the excerpt of the argv ([`argv_auszug`]), the harness, the model and the
/// effort passed on (`null` without one), route and session. The model is `null` for a start without a model (contract 1,
/// "copilot ohne Modell"). A start that leaves the effort out passes `weglassen` here (`start::effort_angabe`, contract 1,
/// "Effort weglassen"), while its argv has no effort option. No other value: no environment, no path, no prompt.
#[must_use]
pub fn zeile(
    harness: &str,
    modell: &str,
    effort: Option<&str>,
    route: &str,
    sitzung: &str,
    argv: &[String],
) -> serde_json::Value {
    serde_json::json!({
        "aktionsname": ZEILE_AKTION,
        "argv": argv_auszug(harness, argv),
        "effort": effort,
        "ergebnis": "vor_uebergabe",
        "harness": harness,
        "modell": Some(modell).filter(|m| !m.is_empty()),
        "route": route,
        "sitzung": sitzung,
    })
}

/// The provider file of `pi`: the guest point of the model path and the one model of the route. With `denkt` the model
/// carries `"reasoning": true` (contract 1, "Startform `pi` mit `reasoning`"; decision of the orchestrator, 28.11.2026): the
/// measured list names more than `off` for it, so pi offers its thinking levels. Without it pi offers only `off`.
#[must_use]
pub fn pi_anbieter(modell: &str, denkt: bool) -> String {
    format!(
        "{{\"providers\":{{\"{PI_ANBIETER}\":{{\"baseUrl\":\"{LOKAL_BASIS}\",\"api\":\"openai-completions\",\"apiKey\":\"{PI_PLATZHALTER}\",\"models\":[{{\"id\":{}{}}}]}}}}}}\n",
        text_schreiben(modell),
        if denkt { ",\"reasoning\":true" } else { "" }
    )
}

/// The configuration file of `opencode`: the provider `wb-lokal` at the guest point of the model path, without a key,
/// with the one model of the route, and its effort as `options.reasoningEffort` of the model (sent as
/// `reasoning_effort`, measured with 1.19.5 for all seven values). With `such_mcp` the search tool of the session is the
/// only MCP server (contract 4): the entry `mcp` names `such-mcp` as a local program without arguments, as for copilot
/// ([`copilot_mcp`]); opencode calls its tool `such-mcp_brain_suche` and asks no question before a call (measured with
/// 1.19.5). The entry holds neither the base address nor `baseURL`, so the form of Windows still finds each exactly once.
/// `None` gives no entry `mcp`. No plugin, no sharing, no update. `lsp` and `formatter` are `false`: opencode starts no
/// language server and no formatter, which would run a program of the project outside the shell of the agent; the file stands
/// before the configuration of the project and `OPENCODE_CONFIG_CONTENT` after it (measured with 1.19.5 and 2.3.2).
/// `snapshot` and `snapshots` are `false`: opencode keeps no snapshot, which runs git over the working folder (1.19.5 reads the
/// first name, 2.3.2 the second; each takes both, measured with `debug config`).
#[must_use]
pub fn opencode_konfig(modell: &str, effort: Option<&str>, such_mcp: Option<&Path>) -> String {
    let befehl = such_mcp.map(|p| [p.to_string_lossy().into_owned()]);
    opencode_konfig_befehl(modell, effort, befehl.as_ref().map(<[String; 1]>::as_slice))
}

/// [`opencode_konfig`] with the full command of the search tool: `befehl` is the program and its arguments, the form of
/// Windows `[<such-mcp.exe>, "--socket", <pipe of the session>]` (contract 1, Windows step 8). `None` gives no entry `mcp`.
#[must_use]
pub fn opencode_konfig_befehl(
    modell: &str,
    effort: Option<&str>,
    befehl: Option<&[String]>,
) -> String {
    let m = text_schreiben(modell);
    let optionen = effort.map_or_else(String::new, |e| {
        format!(",\"options\":{{\"reasoningEffort\":{}}}", text_schreiben(e))
    });
    let mcp = befehl.map_or_else(String::new, |b| {
        let teile: Vec<String> = b.iter().map(|t| text_schreiben(t)).collect();
        format!(
            ",\"mcp\":{{\"such-mcp\":{{\"type\":\"local\",\"command\":[{}],\"enabled\":true}}}}",
            teile.join(",")
        )
    });
    format!(
        "{{\"autoupdate\":false,\"share\":\"disabled\",\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false,\"model\":{},\"provider\":{{\"{PI_ANBIETER}\":{{\"npm\":\"@ai-sdk/openai-compatible\",\"name\":\"{PI_ANBIETER}\",\"options\":{{\"baseURL\":\"{LOKAL_BASIS}\"}},\"models\":{{{m}:{{\"name\":{m},\"tool_call\":true{optionen}}}}}}}}}{mcp}}}\n",
        text_schreiben(&format!("{PI_ANBIETER}/{modell}"))
    )
}

/// The managed settings of copilot, its second data file beside the policy of the gate (bound read-only at
/// `einschluss::COPILOT_VERWALTET_ZIEL`): copilot loads hooks, agents and extensions of the home, the working folder and
/// the plugins no more, admits only a server whose command is exactly `such_mcp` without arguments (the server of
/// [`copilot_mcp`]), and blocks every plugin install. The hooks of the policy keep running. `"mcp"` stays out of the
/// locked surfaces, because that lock blocks the server of `--additional-mcp-config` too (measured with 1.0.116, contract
/// 1, "Konfigurationsorte von copilot").
#[must_use]
pub fn copilot_verwaltet(such_mcp: &Path) -> String {
    format!(
        "{{\"strictPluginOnlyCustomization\":[\"hooks\",\"agents\",\"extensions\"],\"allowManagedHooksOnly\":true,\"allowedMcpServers\":[{{\"serverCommand\":[{}]}}],\"strictKnownMarketplaces\":[]}}\n",
        text_schreiben(&such_mcp.to_string_lossy())
    )
}

/// The MCP file of `claude`: the search tool of the session as the only server (contract 4).
#[must_use]
pub fn claude_mcp(such_mcp: &Path) -> String {
    format!(
        "{{\"mcpServers\":{{\"such-mcp\":{{\"command\":{},\"args\":[]}}}}}}\n",
        text_schreiben(&such_mcp.to_string_lossy())
    )
}

/// The managed settings of `claude` (bound read-only at `einschluss::CLAUDE_VERWALTET_ZIEL`): only their own hooks run, only
/// the server of [`claude_mcp`] is admitted, no marketplace of plugins and no mode without questions. Before every tool call
/// their one hook runs the gate program `gate` with `--format claude`. Claude Code stops a call only for exit code 2 and lets it
/// pass for any other code and when the hook runs out of time (measured with 2.1.346), so the command turns every fault
/// into 2 and ends a hanging gate itself, before the time of the hook is over. A gate that does not know the format ends with
/// 64, and every tool call is stopped (fail closed; contract 1, "Konfigurationsorte von claude").
#[must_use]
pub fn claude_verwaltet(such_mcp: &Path, gate: &Path) -> String {
    let programm = gate.to_string_lossy().replace('\'', r"'\''");
    let befehl = format!(
        "/usr/bin/timeout {CLAUDE_GATE_FRIST} /usr/bin/env -i PATH=/usr/bin:/bin '{programm}' pruefe --format claude --ereignis vor || exit 2"
    );
    format!(
        "{{\"allowManagedHooksOnly\":true,\"allowedMcpServers\":[{{\"serverCommand\":[{}]}}],\"strictKnownMarketplaces\":[],\"permissions\":{{\"disableBypassPermissionsMode\":\"disable\"}},\"hooks\":{{\"PreToolUse\":[{{\"matcher\":\"*\",\"hooks\":[{{\"type\":\"command\",\"command\":{},\"timeout\":30}}]}}]}}}}\n",
        text_schreiben(&such_mcp.to_string_lossy()),
        text_schreiben(&befehl)
    )
}

/// The seconds after which the hook of [`claude_verwaltet`] ends the gate, below the 30 s of the hook itself.
pub const CLAUDE_GATE_FRIST: u32 = 20;

/// The MCP file of copilot: the search tool of the session as the only server (contract 4).
#[must_use]
pub fn copilot_mcp(such_mcp: &Path) -> String {
    format!(
        "{{\"mcpServers\":{{\"such-mcp\":{{\"type\":\"local\",\"command\":{},\"args\":[],\"tools\":[\"*\"]}}}}}}\n",
        text_schreiben(&such_mcp.to_string_lossy())
    )
}

/// The places from which the runtime of a harness would load executable configuration that the agent can write, and how the
/// start closes them; under Windows the working folder and the folder of the container stay from start to start (contract 1,
/// "pi unter Windows", "Bun liest nichts aus Arbeitsordner und Heim"): options of the runtime that switch a place off, empty
/// files in the read-only folder `konfig` of the session that an option names instead of the place, and variables that the
/// start points at `konfig`, and empty read-only folders in `konfig` that a variable names in place of a place in the folder
/// of the container; besides, read-only placeholders for the files and folders the harness reads in `konfig` itself or would
/// otherwise make itself in a place it loads from, so that neither the harness nor the agent makes them. Under Unix the same
/// structure names the places below the home that the enclosure makes read only ([`konfigschutz_unix`]). One entry per
/// harness ([`konfigschutz`]); a harness without an entry has no such protection yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Konfigschutz {
    /// Options of the runtime, each switching a place off.
    pub optionen: &'static [&'static str],
    /// Files in `konfig`, the option that names each and its content: `(name, option, inhalt)` gives `<option><konfig>\<name>`.
    pub dateien: &'static [(&'static str, &'static str, &'static str)],
    /// Variables whose value is `konfig`.
    pub variablen: &'static [&'static str],
    /// Empty folders in `konfig` and the variable that names each: `(name, variable)` gives `<variable>=<konfig>\<name>`.
    pub leere_ordner: &'static [(&'static str, &'static str)],
    /// Windows only: folders in `konfig` in which the app container writes, made after [`Konfigschutz::leere_ordner`] and before
    /// [`Konfigschutz::platzhalter_ordner`] (`winsys::eigen_anlegen_mit_schreiber`): the container adds files and folders there
    /// and changes and removes what it made, and never deletes or renames an entry it did not make, so a placeholder folder in it
    /// stays empty and read-only.
    pub schreib_ordner: &'static [&'static str],
    /// Read-only files with a fixed content, `(place, inhalt)`, that the harness reads there by its own rule or would otherwise
    /// make itself: in `konfig` under Windows, made after [`Konfigschutz::platzhalter_ordner`]; below the home under Unix
    /// (there bound read only).
    pub platzhalter: &'static [(&'static str, &'static str)],
    /// Empty read-only folders that the harness reads there by its own rule or would otherwise make itself, in this order, each
    /// below its parent: in `konfig` under Windows, below the home under Unix.
    pub platzhalter_ordner: &'static [&'static str],
    /// Whether the harness makes lock folders `<name>.lock` beside its files in `konfig`: then `konfig` lets the app container
    /// make folders in it and remove them again, and nothing else (`winsys::eigen_anlegen_mit_unterordnern`).
    pub sperrordner: bool,
    /// Unix only: the places below the home that the enclosure makes as empty read-only folders
    /// ([`einschluss::KONFIG_MASKEN`]); under Windows the whole of `konfig` is read only.
    pub nur_lesbar: &'static [&'static str],
}

/// Bun for `pi`: Bun reads `bunfig.toml` (with `preload`) from the working folder and from the home, and `.env*` from the
/// working folder. `--config=<konfig>\bunfig.toml` names a file of the start instead; its one line loads the preloader of the shell of
/// the gate (`ablauf_win::uebergabe::pi_bunfig`), the empty text here stands only where the start gives none, and then the start
/// ends without a mark. `--no-env-file` switches the `.env` files off,
/// and `--tsconfig-override=<konfig>\tsconfig.json` names `{}` in place of the `tsconfig.json` Bun would look for, as a second
/// layer (measured with Bun 1.4.4 under Windows: a `tsconfig.json` with `paths` in the working folder redirects an import of a
/// file there, and none of `pi` or of the shell). `XDG_CONFIG_HOME` points the global `bunfig.toml` at `konfig` as a second
/// layer (Bun 1.4.4 under Windows read no global `bunfig.toml`, measured). `pi` itself does not read `XDG_CONFIG_HOME`; its
/// own folder comes from `PI_CODING_AGENT_DIR`. In that folder `pi` reads and writes `auth.json` (a value `!<befehl>` runs a
/// command, a provider may name an endpoint), `settings.json` and `trust.json` under lock folders `<name>.lock`, and reads the
/// folders `bin` (first on the `PATH` of its shell), `extensions`, `git`, `npm`, `prompts`, `sessions`, `skills` and `themes`
/// (read in the program 1.7.0). They stand as read-only placeholders; the files hold `{}`, as `pi` writes into a missing
/// `auth.json` itself. So do the other names `pi` reads there: `mcp-auth.json` (OAuth of MCP servers), `models-store.json`
/// (catalogs of providers) and `keybindings.json`, each `{}`; the context files `AGENTS.override.md`, `AGENTS.md` and
/// `CLAUDE.md` (the first one that is a file counts, also in capitals, which the same entry covers under Windows) and
/// `SYSTEM.md` and `APPEND_SYSTEM.md`, each empty (an empty file changes nothing: `pi` keeps its own prompt and adds nothing).
/// Without them the container could make a folder, a junction or a symbolic link to a folder with such a name, since `konfig`
/// lets it make folders (read in the program 1.7.0).
pub const PI_KONFIGSCHUTZ: Konfigschutz = Konfigschutz {
    optionen: &["--no-env-file"],
    dateien: &[
        ("bunfig.toml", "--config=", ""),
        ("tsconfig.json", "--tsconfig-override=", "{}"),
    ],
    variablen: &["XDG_CONFIG_HOME"],
    leere_ordner: &[],
    schreib_ordner: &[],
    platzhalter: &[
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
        ("APPEND_SYSTEM.md", ""),
    ],
    platzhalter_ordner: &[
        "bin",
        "extensions",
        "git",
        "npm",
        "prompts",
        "sessions",
        "skills",
        "themes",
    ],
    sperrordner: true,
    nur_lesbar: &[],
};

/// `opencode` under Windows: without `XDG_CONFIG_HOME` it loads plugins and configuration from
/// `<folder of the container>\.config\opencode`, which the session can write and which stays from start to start.
/// `XDG_CONFIG_HOME` points it at `konfig` instead. There the start makes `opencode\` with an empty `node_modules\`, the lock
/// file and an empty `.gitignore`, so `opencode` installs nothing and writes nothing in its folder. For `grep` and `glob` it
/// looks for `rg.exe` on `PATH`, else in `<cache>\bin\rg.exe`; without `XDG_CACHE_HOME` the cache is
/// `<folder of the container>\.cache\opencode`, which the agent writes (read in the program 2.3.2 for Windows). The `rg.exe` of
/// the product comes first on `PATH` (`ablauf_win::uebergabe::rg_ordner`); as a second layer `XDG_CACHE_HOME` names the
/// read-only folder `cache` in `konfig`. In it `cache\opencode` is a folder the container writes, since `opencode` makes it and
/// writes there at its start (measured in the VM on 13.12.2026: with a read-only `cache` it ended at once with `EPERM` on
/// `mkdir ...\cache\opencode`), and `cache\opencode\bin` is an empty read-only placeholder folder in that, so no `rg.exe`
/// comes there (decision of the orchestrator, 13.12.2026).
pub const OPENCODE_KONFIGSCHUTZ: Konfigschutz = Konfigschutz {
    optionen: &[],
    dateien: &[],
    variablen: &["XDG_CONFIG_HOME"],
    leere_ordner: &[("cache", "XDG_CACHE_HOME")],
    schreib_ordner: &[r"cache\opencode"],
    platzhalter: &[
        (
            r"opencode\package-lock.json",
            einschluss::OPENCODE_SPERRE_INHALT,
        ),
        (r"opencode\.gitignore", ""),
    ],
    platzhalter_ordner: &["opencode", r"opencode\node_modules", r"cache\opencode\bin"],
    sperrordner: false,
    nur_lesbar: &[],
};

/// The protection of the configuration of `harness` under Windows ([`Konfigschutz`]).
#[must_use]
pub fn konfigschutz(harness: &str) -> Option<&'static Konfigschutz> {
    match harness {
        "pi" => Some(&PI_KONFIGSCHUTZ),
        "opencode" => Some(&OPENCODE_KONFIGSCHUTZ),
        _ => None,
    }
}

/// `opencode` under Unix: the enclosure makes `<heim>/.opencode-sitzung/config` an empty read-only folder
/// ([`einschluss::KONFIG_MASKEN`]). Its lock file and its `node_modules` come with the shell of the gate
/// (`ablauf::gate_einrichten`).
pub const OPENCODE_KONFIGSCHUTZ_UNIX: Konfigschutz = Konfigschutz {
    optionen: &[],
    dateien: &[],
    variablen: &[],
    leere_ordner: &[],
    schreib_ordner: &[],
    platzhalter: &[],
    platzhalter_ordner: &[],
    sperrordner: false,
    nur_lesbar: &[
        ".opencode-sitzung/config",
        einschluss::OPENCODE_PROGRAMMORDNER,
    ],
};

/// `pi` under Unix: an empty `settings.json` bound read only ([`einschluss::PI_EINSTELLUNGEN_ZIEL`]), so neither the agent
/// nor `pi` itself sets `shellCommandPrefix` or `shellPath` there, an empty `auth.json` bound read only
/// ([`einschluss::PI_SCHLUESSEL_ZIEL`]), so no key of the agent runs as a command, and an empty read-only folder `bin`
/// ([`einschluss::PI_PROGRAMMORDNER`]), from which `pi` would take `rg` and `fd` before `PATH`.
pub const PI_KONFIGSCHUTZ_UNIX: Konfigschutz = Konfigschutz {
    optionen: &[],
    dateien: &[],
    variablen: &[],
    leere_ordner: &[],
    schreib_ordner: &[],
    platzhalter: &[
        (einschluss::PI_EINSTELLUNGEN_ZIEL, "{}\n"),
        (einschluss::PI_SCHLUESSEL_ZIEL, "{}\n"),
    ],
    platzhalter_ordner: &[],
    sperrordner: false,
    nur_lesbar: &[einschluss::PI_PROGRAMMORDNER],
};

/// `copilot` under Unix, beside its managed settings (`ablauf::copilot_verwaltung_anfuegen`): `--excluded-tools lsp`
/// removes the tool through which the agent starts a language server, `--no-experimental` keeps extensions off even if a
/// settings file of the agent switches the experimental mode on, and its MCP file, its file of language servers and its
/// settings file are empty and bound read only: `copilot mcp add` of the agent fails, no server of the agent stands there,
/// and no status line command, `bashEnv` or hook of the agent stands in the user settings. The options stand at the end
/// of the argv (measured with 1.0.116, contract 1, "Konfigurationsorte von copilot").
///
/// First comes `--available-tools` with [`COPILOT_WERKZEUGE_UNIX`] (lock of the read tool, decision of the orchestrator,
/// 18.12.2026): copilot offers the model only its shell tools and the search tool, so no built-in tool reads or writes a
/// file in the process of copilot, outside the tool cell. Every file access goes through the shell, which is the cell. An
/// allow list also keeps out every tool a later version adds (contract 1, "Werkzeug-Zelle", "Sperre des Lesewerkzeugs").
pub const COPILOT_KONFIGSCHUTZ_UNIX: Konfigschutz = Konfigschutz {
    optionen: &[
        "--available-tools",
        COPILOT_WERKZEUGE_UNIX[0],
        COPILOT_WERKZEUGE_UNIX[1],
        COPILOT_WERKZEUGE_UNIX[2],
        COPILOT_WERKZEUGE_UNIX[3],
        COPILOT_WERKZEUGE_UNIX[4],
        "--excluded-tools",
        "lsp",
        "--no-experimental",
    ],
    dateien: &[],
    variablen: &[],
    leere_ordner: &[],
    schreib_ordner: &[],
    platzhalter: &[
        (einschluss::COPILOT_MCP_KONFIG_ZIEL, "{\"mcpServers\":{}}\n"),
        (einschluss::COPILOT_LSP_KONFIG_ZIEL, "{\"lspServers\":{}}\n"),
        (einschluss::COPILOT_EINSTELLUNGEN_ZIEL, "{}\n"),
    ],
    platzhalter_ordner: &[],
    sperrordner: false,
    nur_lesbar: &[],
};

/// The only tools copilot offers the model under Unix ([`COPILOT_KONFIGSCHUTZ_UNIX`]): the shell and its sessions, and the
/// tool of the search server `such-mcp` (`<server>-<tool>`). Measured with 1.0.115 and 1.0.116: with the list the model sees
/// exactly these five; `view` and `grep` end with "Tool 'view' does not exist" and the file does not reach the model;
/// without it both read a file of a forbidden place through a link in the working folder.
pub const COPILOT_WERKZEUGE_UNIX: [&str; 5] = [
    "bash",
    "read_bash",
    "stop_bash",
    "list_bash",
    "such-mcp-brain_suche",
];

/// `claude` under Unix, beside its managed settings ([`claude_verwaltet`]): `--setting-sources user` leaves out the settings
/// of the working folder, whose hooks and variables would run outside the gate, and the settings file of the user is empty
/// and bound read only (measured with 2.1.332 and 2.1.346, contract 1, "Konfigurationsorte von claude").
pub const CLAUDE_KONFIGSCHUTZ_UNIX: Konfigschutz = Konfigschutz {
    optionen: &["--setting-sources", "user"],
    dateien: &[],
    variablen: &[],
    leere_ordner: &[],
    schreib_ordner: &[],
    platzhalter: &[(einschluss::CLAUDE_EINSTELLUNGEN_ZIEL, "{}\n")],
    platzhalter_ordner: &[],
    sperrordner: false,
    nur_lesbar: &[],
};

/// The protection of the configuration of `harness` under Unix ([`Konfigschutz`]).
#[must_use]
pub fn konfigschutz_unix(harness: &str) -> Option<&'static Konfigschutz> {
    match harness {
        "pi" => Some(&PI_KONFIGSCHUTZ_UNIX),
        "opencode" => Some(&OPENCODE_KONFIGSCHUTZ_UNIX),
        "copilot" => Some(&COPILOT_KONFIGSCHUTZ_UNIX),
        "claude" => Some(&CLAUDE_KONFIGSCHUTZ_UNIX),
        _ => None,
    }
}

/// The options of the runtime of [`Konfigschutz`] for the folder `konfig`: first the options that name the files, then the
/// switches.
#[must_use]
pub fn schutz_optionen(s: &Konfigschutz, konfig: &str) -> Vec<String> {
    s.dateien
        .iter()
        .map(|(name, option, _)| format!(r"{option}{konfig}\{name}"))
        .chain(s.optionen.iter().map(|o| (*o).to_owned()))
        .collect()
}

/// The variables of [`Konfigschutz`] for the folder `konfig`: those with `konfig` itself, then those that name an empty
/// folder in it.
#[must_use]
pub fn schutz_variablen(s: &Konfigschutz, konfig: &str) -> Vec<(String, String)> {
    s.variablen
        .iter()
        .map(|v| ((*v).to_owned(), konfig.to_owned()))
        .chain(
            s.leere_ordner
                .iter()
                .map(|(name, v)| ((*v).to_owned(), format!(r"{konfig}\{name}"))),
        )
        .collect()
}

/// The place of the MCP file of `pi` below the home, its second configuration file beside [`datei_ziel`]: bound
/// read-only like the first, so neither the agent (`pi mcp add` through `bash`) nor any other process of the session can
/// put a server of its own there.
pub const PI_MCP_ZIEL: &str = ".pi/agent/mcp.json";

/// The MCP file of `pi`: the search tool of the session as the only server (contract 4), with `exposure` `direct`, so
/// the model is offered `mcp__such_mcp__brain_suche` like a built-in tool. Without it the tool is reachable only through
/// `codemode`, which `--no-extensions` switches off (measured with pi 1.7.0 and 1.8.0).
#[must_use]
pub fn pi_mcp(such_mcp: &Path) -> String {
    format!(
        "{{\"mcpServers\":{{\"such-mcp\":{{\"command\":{},\"args\":[],\"exposure\":\"direct\"}}}}}}\n",
        text_schreiben(&such_mcp.to_string_lossy())
    )
}

/// The text of the configuration file of the harness, if it has one. `effort` matters only for `opencode`, `denkt` only
/// for `pi` ([`pi_anbieter`]).
#[must_use]
pub fn datei_text(
    harness: &str,
    modell: &str,
    such_mcp: &Path,
    effort: Option<&str>,
    denkt: bool,
) -> Option<String> {
    match harness {
        "pi" => Some(pi_anbieter(modell, denkt)),
        "copilot" => Some(copilot_mcp(such_mcp)),
        "opencode" => Some(opencode_konfig(modell, effort, Some(such_mcp))),
        "claude" => Some(claude_mcp(such_mcp)),
        _ => None,
    }
}

/// The package root of a harness program for the tool cell (`zelle_verboten` of the description, decision G9-4 (c)):
/// `echt` is the program path with every link resolved. In an npm tree the root is the first `node_modules/<package>`
/// from the top (with its scope, `node_modules/@scope/<package>`), so a native program deeper in the package (opencode:
/// `node_modules/opencode-ai/node_modules/opencode-linux-x64/bin/opencode`) gives the outer package (the rule of
/// `lk_ordner` of the postinst). Outside an npm tree it is the program itself, never its folder: that may be `/usr/bin`
/// or hold `node`. `None` for `/` and for a path that ends at `node_modules` or at a scope.
#[must_use]
pub fn zelle_paketwurzel(echt: &Path) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let teile: Vec<Component> = echt.components().collect();
    let Some(nm) = teile.iter().position(|t| t.as_os_str() == "node_modules") else {
        return echt.parent().map(|_| echt.to_path_buf());
    };
    let paket = teile.get(nm + 1)?;
    let ende = if paket.as_os_str().to_string_lossy().starts_with('@') {
        nm + 3
    } else {
        nm + 2
    };
    if ende > teile.len() {
        return None;
    }
    Some(teile[..ende].iter().collect())
}

/// The forbidden places of the tool cell for the harness programs of the configuration (every harness, not only the one
/// that starts: the agent must start none of them; each with its name), resolved by `resolve` (`canonicalize`), each
/// package root once, sorted. A program that does not resolve has no root.
///
/// A root outside every folder of `sichtbar` is left out: the enclosure binds nothing of it, so the agent sees no file
/// of it (`sichtbar` holds `/usr`, the program folders and the working folder, the places the profile binds at the same
/// path). The places bound for git are checked before, in step 6g ([`harness_ausser_git`]). A root in the working folder
/// stays, and the enclosure refuses it as a forbidden place (fail closed).
///
/// Every visible root must be of a measured form ([`zelle_form_ungemessen`]; `kopf` gives the first bytes of the
/// resolved program, [`kopf_lesen`]), and no platform package of its harness may lie beside it ([`zelle_geschwister`];
/// `namen` gives the names in a folder, `None` when it cannot be read). A visible program whose path ends at
/// `node_modules` or at a scope has no root and ends the start with `npm-pfad`. pi, visible or not, must be a package of
/// [`ZELLE_FASSUNGEN`] in a read version (`fassung` gives name and version of a root, [`fassung_lesen`]).
///
/// # Errors
/// The word of the form of the first program whose form is not measured (Z-W1, decision of the orchestrator: fail
/// closed); the path is not named.
pub fn zelle_verboten<'a>(
    programme: impl IntoIterator<Item = (&'a str, &'a Path)>,
    sichtbar: &[&Path],
    mut resolve: impl FnMut(&Path) -> Option<std::path::PathBuf>,
    mut kopf: impl FnMut(&Path) -> Option<Vec<u8>>,
    mut namen: impl FnMut(&Path) -> Option<Vec<std::ffi::OsString>>,
    mut fassung: impl FnMut(&Path) -> Option<(String, String)>,
) -> Result<Vec<std::path::PathBuf>, &'static str> {
    let mut orte = Vec::new();
    for (name, programm) in programme {
        let Some(echt) = resolve(programm) else {
            continue;
        };
        // a visible path that ends at `node_modules` or at a scope has no root: no forbidden place would cover it
        let Some(wurzel) = zelle_paketwurzel(&echt) else {
            if sichtbar.iter().any(|s| echt.starts_with(s)) {
                return Err("npm-pfad");
            }
            continue;
        };
        // the version of pi holds for every root, also one the enclosure does not bind (review 14.12.2026, M3)
        if let Some(wort) = zelle_fassung_ungelesen(name, &echt, &wurzel, &mut fassung) {
            return Err(wort);
        }
        if !sichtbar.iter().any(|s| wurzel.starts_with(s)) {
            continue;
        }
        if let Some(wort) = zelle_form_ungemessen(name, &echt, kopf(&echt).as_deref()) {
            return Err(wort);
        }
        if let Some(wort) = zelle_geschwister(name, &echt, &wurzel, &mut namen) {
            return Err(wort);
        }
        orte.push(wurzel);
    }
    orte.sort();
    orte.dedup();
    Ok(orte)
}

/// [`zelle_verboten`] with the host: `canonicalize`, [`kopf_lesen`], [`ordner_namen`] and [`fassung_lesen`]. A
/// program that is missing has no root; a program that cannot be resolved for another reason ends the start with
/// `unlesbar` (fail closed: it may exist, and without a root the agent could start it).
///
/// # Errors
/// As [`zelle_verboten`], and `unlesbar`.
pub fn zelle_verboten_echt<'a>(
    programme: impl IntoIterator<Item = (&'a str, &'a Path)>,
    sichtbar: &[&Path],
) -> Result<Vec<std::path::PathBuf>, &'static str> {
    let unlesbar = std::cell::Cell::new(false);
    let orte = zelle_verboten(
        programme,
        sichtbar,
        |p| match std::fs::canonicalize(p) {
            Ok(echt) => Some(echt),
            Err(e) => {
                unlesbar.set(unlesbar.get() || e.kind() != std::io::ErrorKind::NotFound);
                None
            }
        },
        kopf_lesen,
        ordner_namen,
        fassung_lesen,
    )?;
    if unlesbar.get() {
        return Err("unlesbar");
    }
    Ok(orte)
}

/// The most links on the way to a program, as in the kernel (`ELOOP`).
const VERWEISE_MAX: usize = 40;

/// The way to `programm` as the system walks it: every path it passes, part by part, and behind a link (`read_link`) every
/// part of its target, down to the first part that is missing. The second value is the resolved program, `None` when a part
/// is missing.
///
/// # Errors
/// `unlesbar` when a part or a link cannot be read for another reason, or after [`VERWEISE_MAX`] links.
fn weg_zum_programm(
    programm: &Path,
) -> Result<(Vec<std::path::PathBuf>, Option<std::path::PathBuf>), &'static str> {
    use std::path::{Component, PathBuf};
    let mut weg = Vec::new();
    let mut ort = PathBuf::new();
    let mut rest = programm.to_path_buf();
    let mut verweise = 0..VERWEISE_MAX;
    loop {
        let mut teile = rest.components();
        let Some(teil) = teile.next() else {
            return Ok((weg, Some(ort)));
        };
        let danach = teile.as_path().to_path_buf();
        match teil {
            Component::CurDir => {}
            Component::ParentDir => {
                ort.pop();
            }
            Component::Prefix(_) | Component::RootDir => ort.push(teil),
            Component::Normal(name) => {
                ort.push(name);
                weg.push(ort.clone());
                let art = match std::fs::symlink_metadata(&ort) {
                    Ok(m) => m.file_type(),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((weg, None)),
                    Err(_) => return Err("unlesbar"),
                };
                if art.is_symlink() {
                    verweise.next().ok_or("unlesbar")?;
                    let ziel = std::fs::read_link(&ort).map_err(|_| "unlesbar")?;
                    ort.pop();
                    rest = ziel.join(danach);
                    continue;
                }
            }
        }
        rest = danach;
    }
}

/// The form in which [`harness_ausser_git`] compares two paths: as it stands under Unix; under Windows without the prefix `\\?\`
/// and in lower case, since Windows does not tell the spellings apart.
///
/// # Errors
/// `unlesbar` under Windows for a path that is no text.
fn vergleichsform(pfad: &Path) -> Result<std::path::PathBuf, &'static str> {
    if !cfg!(windows) {
        return Ok(pfad.to_path_buf());
    }
    let text = pfad.to_str().ok_or("unlesbar")?;
    let text = text.strip_prefix(r"\\?\").unwrap_or(text);
    Ok(text.to_lowercase().into())
}

/// Step 6g: no harness of the configuration lies in a place the enclosure binds for git (`orte`, [`einschluss::git_orte`]),
/// and no way to one leads through such a place. Every program counts, also one whose harness does not start.
///
/// - The package root lies in, on or above no place. [`zelle_verboten`] leaves out a root the profile does not bind; in such
///   a place the agent would see it, and no forbidden place would cover it. A program without a root
///   ([`zelle_paketwurzel`]) counts with its own path.
/// - No part of the way to the program lies in or on a place ([`weg_zum_programm`]: the path as it stands, every link, also
///   a linked folder, and every step of its target). The agent writes there and could turn the link to another program for
///   the next start. This holds for a missing program too.
///
/// Each place counts as it stands and with its links resolved.
///
/// # Errors
/// `git-ort` for such a harness; `unlesbar` when a program or a place cannot be resolved for another reason than a missing
/// path (fail closed).
pub fn harness_ausser_git<'a>(
    programme: impl IntoIterator<Item = &'a Path>,
    orte: &[std::path::PathBuf],
) -> Result<(), &'static str> {
    use einschluss::pfad::{innerhalb, ueberlappt};
    let mut alle = orte
        .iter()
        .map(|o| vergleichsform(o))
        .collect::<Result<Vec<_>, _>>()?;
    for ort in orte {
        match std::fs::canonicalize(ort) {
            Ok(echt) => alle.push(vergleichsform(&echt)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("unlesbar"),
        }
    }
    for programm in programme {
        let (weg, echt) = weg_zum_programm(programm)?;
        let weg = weg
            .iter()
            .map(|teil| vergleichsform(teil))
            .collect::<Result<Vec<_>, _>>()?;
        let wurzel = match echt {
            Some(echt) => {
                // the way keeps the spelling of the configuration and short names; the system knows one form
                let echt = if cfg!(windows) {
                    std::fs::canonicalize(&echt).map_err(|_| "unlesbar")?
                } else {
                    echt
                };
                Some(vergleichsform(&zelle_paketwurzel(&echt).unwrap_or(echt))?)
            }
            None => None,
        };
        if alle.iter().any(|ort| {
            weg.iter().any(|teil| innerhalb(teil, ort))
                || wurzel.as_ref().is_some_and(|w| ueberlappt(w, ort))
        }) {
            return Err("git-ort");
        }
    }
    Ok(())
}

/// The names in the folder `ordner` for [`zelle_verboten`]; `None` when the folder or one of its entries cannot be
/// read (alt: an entry that could not be read was left out, and a platform package with it).
#[must_use]
pub fn ordner_namen(ordner: &Path) -> Option<Vec<std::ffi::OsString>> {
    std::fs::read_dir(ordner)
        .ok()?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<_, _>>()
        .ok()
}

/// The npm packages whose root is measured, per harness: installed globally with npm, the native program of the
/// platform nested below the package (measured on the Linux build host, 10.12.2026; claude 2.1.332 and 2.1.346 on
/// 15.12.2026: `bin/claude.exe` is the native program itself, a hard link of the nested one).
const ZELLE_PAKETE: [(&str, &str); 5] = [
    ("pi", "@mariozechner/pi-coding-agent"),
    ("pi", "@earendil-works/pi-coding-agent"),
    ("copilot", "@github/copilot"),
    ("opencode", "opencode-ai"),
    ("claude", "@anthropic-ai/claude-code"),
];

/// `None` when the root of `echt` (the resolved program of the harness `harness`) is of a measured form, otherwise the
/// word of the form (Z-W1, decision of the orchestrator: fail closed, a form joins only after a measurement):
///
/// - a path of the store of pnpm (`.pnpm`): `pnpm`;
/// - in an npm tree, the outer package must be the measured package of this harness ([`ZELLE_PAKETE`]); a platform
///   package hoisted next to it (`node_modules/opencode-linux-x64`): `hochgezogen`; any other package: `paket`; a path
///   that ends at `node_modules` or at a scope: `npm-pfad`;
/// - outside an npm tree, the program itself, unless it is a script that names `node_modules` or `.pnpm` in its first
///   bytes (`kopf`), as a shim of pnpm does: `shim`; a program whose first bytes cannot be read: `unlesbar`.
#[must_use]
pub fn zelle_form_ungemessen(
    harness: &str,
    echt: &Path,
    kopf: Option<&[u8]>,
) -> Option<&'static str> {
    if echt.components().any(|c| c.as_os_str() == ".pnpm") {
        return Some("pnpm");
    }
    let Some(wurzel) = zelle_paketwurzel(echt) else {
        return Some("npm-pfad");
    };
    if let Some(nm) = echt
        .components()
        .position(|t| t.as_os_str() == "node_modules")
    {
        let paket: std::path::PathBuf = wurzel.components().skip(nm + 1).collect();
        if ZELLE_PAKETE
            .iter()
            .any(|(h, p)| *h == harness && paket == Path::new(p))
        {
            return None;
        }
        let name = paket.to_string_lossy();
        let plattform = ZELLE_PLATTFORM.iter().any(|t| name.contains(t));
        return Some(if plattform { "hochgezogen" } else { "paket" });
    }
    let Some(k) = kopf else {
        return Some("unlesbar");
    };
    let enthaelt = |muster: &[u8]| k.windows(muster.len()).any(|w| w == muster);
    (k.starts_with(b"#!") && (enthaelt(b"node_modules") || enthaelt(b".pnpm"))).then_some("shim")
}

/// The packages of `pi` whose sources of `!` commands are read, with the read versions (review 14.12.2026, M2; read on
/// peer on 14.12.2026 from the packed archives of npm). Any other version of these packages ends the start with
/// `fassung` (fail closed, decision of the orchestrator, 14.12.2026).
pub const ZELLE_FASSUNGEN: [(&str, &[&str]); 2] = [
    ("@earendil-works/pi-coding-agent", &["1.6.1", "1.7.0"]),
    ("@mariozechner/pi-coding-agent", &["0.73.1"]),
];

/// For `pi`, `Some("fassung")` unless its version is certain (review 14.12.2026, M2 and M3; fail closed): the root of
/// `echt` lies in an npm tree, is a package of [`ZELLE_FASSUNGEN`], and `fassung` gives for it the name of that package
/// and one of its read versions. A pi outside an npm tree (a checkout, a program of its own) has no read version.
/// `None` for every other harness.
fn zelle_fassung_ungelesen(
    harness: &str,
    echt: &Path,
    wurzel: &Path,
    fassung: &mut impl FnMut(&Path) -> Option<(String, String)>,
) -> Option<&'static str> {
    if harness != "pi" {
        return None;
    }
    let Some(nm) = echt
        .components()
        .position(|t| t.as_os_str() == "node_modules")
    else {
        return Some("fassung");
    };
    let paket: std::path::PathBuf = wurzel.components().skip(nm + 1).collect();
    let gelesen = ZELLE_FASSUNGEN
        .iter()
        .find(|(p, _)| paket == Path::new(p))
        .map_or(&[][..], |(_, f)| *f);
    let gut = fassung(wurzel)
        .is_some_and(|(n, f)| paket == Path::new(&n) && gelesen.contains(&f.as_str()));
    (!gut).then_some("fassung")
}

/// The fields `name` and `version` of `<wurzel>/package.json` for [`zelle_verboten`]; `None` when the file cannot be
/// read, is no JSON object or lacks a text in either field.
#[must_use]
pub fn fassung_lesen(wurzel: &Path) -> Option<(String, String)> {
    let text = std::fs::read(wurzel.join("package.json")).ok()?;
    let wert: serde_json::Value = serde_json::from_slice(&text).ok()?;
    let feld = |n: &str| wert.get(n)?.as_str().map(str::to_owned);
    Some((feld("name")?, feld("version")?))
}

/// The options without which `pi` does not start (review 14.12.2026, M2): `--no-extensions` leaves out every extension
/// but those named with `-e`, and `--no-approve` makes the working folder untrusted before any stored decision
/// (`core/project-trust.js:19-20` of pi 1.6.1 and 1.7.0). The built-in MCP extension that lauf loads reads
/// `<arbeit>/.pi/mcp.json`, which the cell can write, only in a trusted project, and runs its `!` values.
pub const PI_PFLICHT: [&str; 2] = ["--no-extensions", "--no-approve"];

/// The options of `pi` that trust the working folder; none may stand in its arguments.
const PI_VERTRAUEN: [&str; 2] = ["--approve", "-a"];

/// `Some("pi-argumente")` unless the arguments `argv` of `pi` begin, right after the program, in the order of
/// [`crate::gate::pi_optionen`]: the first option of [`PI_PFLICHT`], then any pairs `-e <file>`, then the second; and no
/// word is one of [`PI_VERTRAUEN`] (review 14.12.2026, N7: the place counts, not the count, since pi takes the word
/// after `-e`, `--model` or `--provider` as a value and every word after `--` as a message). `None` for every other
/// harness.
#[must_use]
pub fn pi_argv_ungeprueft(harness: &str, argv: &[String]) -> Option<&'static str> {
    if harness != "pi" {
        return None;
    }
    let wort = |i: usize, w: &str| argv.get(i).is_some_and(|a| a == w);
    let mut i = 2;
    while wort(i, "-e") {
        i += 2;
    }
    let vorn = wort(1, PI_PFLICHT[0]) && wort(i, PI_PFLICHT[1]);
    let vertraut = argv.iter().any(|a| PI_VERTRAUEN.contains(&a.as_str()));
    (!vorn || vertraut).then_some("pi-argumente")
}

/// The harnesses whose own tools for files are switched off under Unix and measured ([`COPILOT_WERKZEUGE_UNIX`]): with them
/// every file access of the model goes through the shell, which is the tool cell (contract 1, "Sperre des Lesewerkzeugs").
pub const LESEWERKZEUG_GESPERRT: [&str; 1] = ["copilot"];

/// `Some("lesewerkzeug")` when the settings have the block `harness` (`harness_block`), the tool cell has forbidden places
/// (`verboten`) and `harness` is not one of [`LESEWERKZEUG_GESPERRT`]: its own read tool runs in its process, outside the
/// cell, and would reach the forbidden places (decision of the orchestrator, 18.12.2026; fail closed). `None` otherwise;
/// without the block nothing changes, and the limit stays (contract 1, OPEN Z-B5).
#[must_use]
pub fn lesewerkzeug_offen(
    harness: &str,
    harness_block: bool,
    verboten: bool,
) -> Option<&'static str> {
    (harness_block && verboten && !LESEWERKZEUG_GESPERRT.contains(&harness))
        .then_some("lesewerkzeug")
}

/// The only tools `pi` offers the model with the block `harness` under Unix ([`werkzeug_schalter`]): its shell and the tool
/// of the search server `such-mcp` as [`pi_mcp`] names it. `--tools` is an allow list of built-in, extension and MCP tools
/// once an entry starts with `mcp__` (`pi --help` and `the previous implementation` of 1.10.0; MCP filter since 1.0.4 by its changelog).
/// The switch is not measured: it does not lift the lock ([`lesewerkzeug_offen`]; contract 1, "Sperre des Lesewerkzeugs").
pub const PI_WERKZEUGE_UNIX: [&str; 2] = ["bash", "mcp__such_mcp__brain_suche"];

/// The only tools `opencode` offers the model with the block `harness` under Unix ([`opencode_mit_werkzeugsperre`]): its
/// shell (`bash`, the tool and permission name of 1.19.5) and the tool of the search server (`such-mcp_brain_suche`).
pub const OPENCODE_WERKZEUGE_UNIX: [&str; 2] = ["bash", "such-mcp_brain_suche"];

/// The switches of the own read tools of `harness` with the block `harness` under Unix, at the end of the argv: for `pi`
/// `--tools` with [`PI_WERKZEUGE_UNIX`], for every other harness none (`opencode` takes them in its configuration file,
/// [`opencode_mit_werkzeugsperre`]; copilot has its allow list always, [`COPILOT_KONFIGSCHUTZ_UNIX`]). The switches do not
/// lift the lock of [`lesewerkzeug_offen`]; they are admitted only after a measured switch-off (contract 1, "Sperre des
/// Lesewerkzeugs").
#[must_use]
pub fn werkzeug_schalter(harness: &str) -> Vec<String> {
    match harness {
        "pi" => vec!["--tools".to_owned(), PI_WERKZEUGE_UNIX.join(",")],
        _ => Vec::new(),
    }
}

/// The configuration text `text` of `opencode` ([`opencode_konfig`]) with the entry `permission` first: `"*"` is `deny`,
/// then each of [`OPENCODE_WERKZEUGE_UNIX`] is `allow`. opencode 1.19.5 hides every tool whose last matching rule with the
/// pattern `*` is `deny` (`Permission.disabled`, source of v1.19.5, `packages/opencode/src/permission/index.ts`); the rules
/// keep the order of the keys, so only the shell and the search tool stay. Not measured; it does not lift the lock of
/// [`lesewerkzeug_offen`]. `None` when `text` is no object.
#[must_use]
pub fn opencode_mit_werkzeugsperre(text: &str) -> Option<String> {
    let rest = text.strip_prefix('{')?;
    let erlaubt: Vec<String> = OPENCODE_WERKZEUGE_UNIX
        .iter()
        .map(|w| format!(",{}:\"allow\"", text_schreiben(w)))
        .collect();
    Some(format!(
        "{{\"permission\":{{\"*\":\"deny\"{}}},{rest}",
        erlaubt.concat()
    ))
}

/// The words that mark a platform package by its name (`opencode-linux-x64`, `@github/copilot-linux-x64`).
const ZELLE_PLATTFORM: [&str; 4] = ["-linux-", "-darwin-", "-win32-", "-windows-"];

/// The name prefix of the platform packages of a harness in the folder of its root (the scope `@github` for copilot,
/// `@anthropic-ai` for claude).
const ZELLE_PLATTFORM_PRAEFIX: [(&str, &str); 3] = [
    ("opencode", "opencode-"),
    ("copilot", "copilot-"),
    ("claude", "claude-code-"),
];

/// `Some("hochgezogen")` when the root of `echt` lies in an npm tree and a platform package of the harness lies beside
/// it (in the folder of the root, [`ZELLE_PLATTFORM_PRAEFIX`] and [`ZELLE_PLATTFORM`]): a tool that hoists (bun, yarn,
/// npm in a project) puts the native program there, outside the forbidden root, and the agent could start it as a
/// second harness. `Some("unlesbar")` when that folder cannot be read (fail closed). Outside an npm tree, and for a
/// harness without platform packages, `None`.
fn zelle_geschwister(
    harness: &str,
    echt: &Path,
    wurzel: &Path,
    namen: &mut impl FnMut(&Path) -> Option<Vec<std::ffi::OsString>>,
) -> Option<&'static str> {
    if !echt.components().any(|c| c.as_os_str() == "node_modules") {
        return None;
    }
    let (_, praefix) = ZELLE_PLATTFORM_PRAEFIX
        .iter()
        .find(|(h, _)| *h == harness)?;
    let Some(liste) = namen(wurzel.parent()?) else {
        return Some("unlesbar");
    };
    liste
        .iter()
        .map(|n| n.to_string_lossy())
        .any(|n| n.starts_with(praefix) && ZELLE_PLATTFORM.iter().any(|t| n.contains(t)))
        .then_some("hochgezogen")
}

/// The first 4096 bytes of `pfad` for [`zelle_form_ungemessen`]; `None` when it cannot be read.
#[must_use]
pub fn kopf_lesen(pfad: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(pfad)
        .ok()?
        .take(4096)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

#[cfg(test)]
mod zelle_tests;

#[cfg(test)]
mod tests;

/// The file name of the shim of the MCP hub beside `programme.such_mcp` (contract `dienst`, Nachtrag 18.12.2026 "MCP-Hub je Sitzung",
/// point 6; the package puts both into the same folder).
pub const WERKBANK_SHIM: &str = "werkbank-mcp-shim";

/// The name of the one MCP entry of the hub at every harness.
pub const WERKBANK_SERVER: &str = "werkbank";

/// Contract `dienst`, Nachtrag "MCP-Hub je Sitzung", point 6: the configuration text `text` of an MCP file or of managed settings
/// with exactly one more server, `werkbank`, whose program is `shim` without arguments (it connects to the fixed socket of the hub
/// in the enclosure). The entry stands first in `mcpServers` (claude, copilot, pi) or in `mcp` (opencode); managed settings admit
/// its command beside the search tool. `shim` `None` gives `text` unchanged. `None` when the text has not exactly one place for the
/// entry (fail closed: the caller starts without the hub).
#[must_use]
pub fn mit_werkbank(harness: &str, text: &str, shim: Option<&Path>) -> Option<String> {
    let Some(shim) = shim else {
        return Some(text.to_owned());
    };
    let s = text_schreiben(&shim.to_string_lossy());
    let (anker, eintrag) = if text.contains("\"allowedMcpServers\":[") {
        (
            "\"allowedMcpServers\":[",
            format!("{{\"serverCommand\":[{s}]}},"),
        )
    } else {
        match harness {
            "claude" => (
                "{\"mcpServers\":{",
                format!("\"{WERKBANK_SERVER}\":{{\"command\":{s},\"args\":[]}},"),
            ),
            "copilot" => (
                "{\"mcpServers\":{",
                format!(
                    "\"{WERKBANK_SERVER}\":{{\"type\":\"local\",\"command\":{s},\"args\":[],\"tools\":[\"*\"]}},"
                ),
            ),
            "pi" => (
                "{\"mcpServers\":{",
                format!(
                    "\"{WERKBANK_SERVER}\":{{\"command\":{s},\"args\":[],\"exposure\":\"direct\"}},"
                ),
            ),
            "opencode" => (
                ",\"mcp\":{",
                format!(
                    "\"{WERKBANK_SERVER}\":{{\"type\":\"local\",\"command\":[{s}],\"enabled\":true}},"
                ),
            ),
            _ => return None,
        }
    };
    (text.matches(anker).count() == 1)
        .then(|| text.replacen(anker, &format!("{anker}{eintrag}"), 1))
}
