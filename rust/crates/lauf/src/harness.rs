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
/// the model; `sitzung` (the session option of version 2) stands at the end.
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
/// working folder. `--config=<konfig>\bunfig.toml` names an empty file instead, `--no-env-file` switches the `.env` files off,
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
pub const COPILOT_KONFIGSCHUTZ_UNIX: Konfigschutz = Konfigschutz {
    optionen: &["--excluded-tools", "lsp", "--no-experimental"],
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

/// The protection of the configuration of `harness` under Unix ([`Konfigschutz`]).
#[must_use]
pub fn konfigschutz_unix(harness: &str) -> Option<&'static Konfigschutz> {
    match harness {
        "pi" => Some(&PI_KONFIGSCHUTZ_UNIX),
        "opencode" => Some(&OPENCODE_KONFIGSCHUTZ_UNIX),
        "copilot" => Some(&COPILOT_KONFIGSCHUTZ_UNIX),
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
        _ => None,
    }
}

#[cfg(test)]
mod tests;
