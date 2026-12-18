//! Step 8 of "Lauf starten" under Windows, the pure parts (contract windows-einschluss, steps 8a to 8c and "Umgebung des
//! Agenten"; contract `dienst`, section 21a point 5, form `geerbt`; contract 1, "pi unter Windows: Start mit Bun" and the
//! decisions of the track of 04.12.2026): the argv of the agent, the argv of the starter of `wb-dienst` in the form `geerbt`,
//! and the environment of the agent. Windows has no exec: this program starts the starter, which makes the agent suspended,
//! sends `lauf_start`, lets it run, waits for it and ends with its exit code.
//!
//! Nothing here opens a file or calls the system; the places of the system come in as values.

use std::path::Path;

/// The parent folder of the Windows path `pfad`, cut at the last `\` (the same on every system). `None` without one.
fn eltern(pfad: &str) -> Option<&str> {
    let (e, name) = pfad.rsplit_once('\\')?;
    (!e.is_empty() && !name.is_empty() && !e.ends_with(':')).then_some(e)
}

/// The product folder: the parent folder of the folder of `programme.kind` (`<Produktordner>\bin\wb-dienst.exe`; decision of the
/// track, 04.12.2026, point 5). `None` when the path has no such two parents.
#[must_use]
pub fn produktordner(kind: &Path) -> Option<String> {
    let k = kind.to_str()?;
    eltern(eltern(k)?).map(str::to_owned)
}

/// Bun of the product: `<Produktordner>\lib\bun\bun.exe` (decision of the track, 04.12.2026, point 5).
#[must_use]
pub fn bun(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\lib\bun\bun.exe"))
}

/// The options with which Bun starts: never an install from a registry (rule of the orchestrator, 04.12.2026).
pub const BUN_OPTIONEN: [&str; 1] = ["--no-install"];

/// The shell of the gate for `pi` in the product: `<Produktordner>\lib\gate\pi\wb-gate.js` (contract `gate`, section 9, column
/// "Ziel Windows"). Its sha256 is `crate::gate::PI_HUELLE_SHA256`, as under Linux.
#[must_use]
pub fn pi_huelle(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\lib\gate\pi\wb-gate.js"))
}

/// The preloader of the shell of `pi` in the product: `<Produktordner>\lib\gate\pi\wb-gate-vorlader.cjs`, next to the shell
/// ([`crate::gate::VORLADER_NAME`]). Its sha256 is `crate::gate::PI_VORLADER_SHA256`, as under Linux.
#[must_use]
pub fn pi_vorlader(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\lib\gate\pi\{}", crate::gate::VORLADER_NAME))
}

/// The name of the configuration of Bun in `konfig`, named by `--config=` ([`crate::harness::PI_KONFIGSCHUTZ`]).
pub const PI_BUNFIG: &str = "bunfig.toml";

/// The content of [`PI_BUNFIG`]: the one line `preload = ["<vorlader>"]`, so Bun runs the preloader before `cli.js`, which can start
/// no child earlier (addendum "Kanal der Marke", `rust/spec/start/marke-kanal.md`, section 9 point 5). The path stands with `/`, the
/// form measured in the VM with Bun 1.4.4. `None` unless `vorlader` is a path with a drive without a quote, a `/` or a control
/// character, which no path of Windows holds and which would end the text of TOML.
#[must_use]
pub fn pi_bunfig(vorlader: &str) -> Option<String> {
    let laufwerk = vorlader.as_bytes();
    let gut = laufwerk.first().is_some_and(u8::is_ascii_alphabetic)
        && laufwerk.get(1..3) == Some(br":\".as_slice())
        && !vorlader.contains(['"', '/'])
        && !vorlader.chars().any(char::is_control);
    gut.then(|| format!("preload = [\"{}\"]\n", vorlader.replace('\\', "/")))
}

/// The recall shell of `pi` in the product: `<Produktordner>\lib\brain\pi\wb-recall.js` (contract `brain-hooks`, section 4.7).
/// Its sha256 is `crate::gate::PI_RECALL_SHA256`.
#[must_use]
pub fn pi_recall(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\lib\brain\pi\wb-recall.js"))
}

/// The gate program of the product: `<Produktordner>\bin\wb-gate.exe` (contract `gate`, section 2); the shell starts it.
#[must_use]
pub fn gate_programm(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\bin\wb-gate.exe"))
}

/// The shell of the gate for `opencode` in the product: `<Produktordner>\lib\gate\opencode\wb-gate.js` (contract `gate`,
/// section 9; line `lib/gate/opencode/wb-gate.js` of `paket/windows-x64/lieferumfang.txt`). Its sha256 is
/// [`OPENCODE_HUELLE_SHA256`] (decision of the orchestrator, 16.12.2026).
#[must_use]
pub fn opencode_huelle(kind: &Path) -> Option<String> {
    produktordner(kind).map(|p| format!(r"{p}\lib\gate\opencode\wb-gate.js"))
}

/// The sha256 of the shell of `opencode` in lower-case hex: the one of its line in the positive list of the Windows package
/// (`eigen:huellen/opencode/wb-gate.js:<sha256>`; a test compares both and the source file). A start of `opencode` under Windows
/// follows only with a shell of this sha256 (decision of the orchestrator, 16.12.2026).
pub const OPENCODE_HUELLE_SHA256: &str =
    "a8a3015aee48956ca8f1c276d5e254907b2b803605e58d97c74646b316277b0d";

/// The fixed sha256 of the program of copilot 1.0.117 under Windows, in lower-case hex (decision of the orchestrator,
/// 16.12.2026): a start of copilot under Windows follows only with a program of exactly this sum
/// ([`super::sitzung::copilot_fassung_pruefen`]), as for `opencode`. Any other program does not start (fail closed, 69
/// `lauf.harness_fehlt`), and so does a missing sum (`None`). Origin of the sum: computed from the package of the pilot version
/// (`copilot.exe` 1.0.117 Windows x64, 205378848 bytes), 16.12.2026; the start in the VM is not measured yet.
#[cfg(not(test))]
pub const COPILOT_WINDOWS_SHA256: Option<&str> = COPILOT_WINDOWS_SHA256_FEST;

/// The same constant in the tests: the sum of the stand-in [`COPILOT_ATTRAPPEN_SUMME`], so the starts of copilot of the tests
/// run through the check; the fixed value is [`COPILOT_WINDOWS_SHA256_FEST`] and has its own tests.
#[cfg(test)]
pub const COPILOT_WINDOWS_SHA256: Option<&str> = Some(COPILOT_ATTRAPPEN_SUMME);

/// The fixed value of [`COPILOT_WINDOWS_SHA256`] (a test checks its form): the sha256 of `copilot.exe` 1.0.117 Windows x64,
/// computed from the package of the pilot version, 16.12.2026 (decision of the orchestrator); the start in the VM is not
/// measured yet.
pub const COPILOT_WINDOWS_SHA256_FEST: Option<&str> =
    Some("2cb31175c781ab41a46ae6916c7332d9f05dca3fe298aaa29c8b71b7e11b9734");

/// The sum of the stand-in for the program of copilot in the tests; it is no sum of any file.
#[cfg(test)]
pub const COPILOT_ATTRAPPEN_SUMME: &str =
    "c0911ac0c0911ac0c0911ac0c0911ac0c0911ac0c0911ac0c0911ac0c0911ac0";

/// The `file` URL of the absolute Windows path `pfad` with a drive (`C:\a b\c.js` gives `file:///C:/a%20b/c.js`): `\` becomes
/// `/`, and every byte of the UTF-8 form other than an ASCII letter, a digit, `-`, `.`, `_`, `~` and `/` is percent-encoded,
/// except the `:` of the drive. `None` for any other form: no drive, a path that is not absolute, the forms `\\?\` and UNC, or a
/// part `.` or `..`.
#[must_use]
pub fn datei_url(pfad: &str) -> Option<String> {
    let b = pfad.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return None;
    }
    let rest = &pfad[3..];
    if rest
        .split('\\')
        .any(|t| t.is_empty() || t == "." || t == "..")
    {
        return None;
    }
    let mut url = format!("file:///{}:/", char::from(b[0]));
    for &c in rest.as_bytes() {
        match c {
            b'\\' => url.push('/'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                url.push(char::from(c));
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                url.push('%');
                url.push(char::from(HEX[usize::from(c >> 4)]));
                url.push(char::from(HEX[usize::from(c & 15)]));
            }
        }
    }
    Some(url)
}

/// The configuration of `opencode` (`OPENCODE_CONFIG_CONTENT`, [`opencode_konfig`]) with the shell of the gate as its only
/// plugin, as under Linux (`crate::gate::Gate::opencode_konfig`, key `plugin`): `{"plugin":[<url>],` before the rest of the
/// object. `url` is the `file` URL of the checked shell ([`datei_url`]). `None` unless `konfig` is an object that names no
/// `plugin` yet.
#[must_use]
pub fn opencode_mit_plugin(konfig: &str, url: &str) -> Option<String> {
    use einstellungen::json::text_schreiben;
    let rest = konfig.strip_prefix("{\"")?;
    if konfig.contains("\"plugin\"") {
        return None;
    }
    Some(format!("{{\"plugin\":[{}],\"{rest}", text_schreiben(url)))
}

/// The options `pi` gets under Windows after those of the gate: `--no-skills`, because the home of the agent is the folder of
/// the container, which stays from start to start of the project, and pi reads `~/.agents/skills` from it whatever the trust
/// of the project.
pub const PI_WINDOWS_OPTIONEN: [&str; 1] = ["--no-skills"];

/// The option of `pi` after [`PI_WINDOWS_OPTIONEN`] in a start without a conversation of its own ([`Agent::sitzung`] empty, a
/// start of version 1): pi then writes no conversation anywhere.
pub const PI_OHNE_GESPRAECH: &str = "--no-session";

/// A bare program name is not looked up in the current folder first (`NeedCurrentDirectoryForExePathW`, which libuv and
/// `where.exe` ask): the harness runs in the working folder, which the agent writes, and pi starts `where`, `rg` and `fd` by their
/// bare names (read in the npm package 1.7.0, `utils/shell.js`, `utils/tools-manager.js`). A program of that name in the working
/// folder would otherwise run with the token of the harness, past the gate. In the environment of every harness under Windows.
pub const KEIN_ARBEITSORDNER_IM_PFAD: (&str, &str) = ("NoDefaultCurrentDirectoryInExePath", "1");

/// The folder of the delivered search program ripgrep: `<Produktordner>\lib\rg` (contract `paket`, "Geliefertes Suchprogramm
/// ripgrep (Windows)", OPEN 59; contract 1, "Suchprogramm rg unter Windows"). The product folder is the parent folder of the
/// folder of the own program `programm` (`<Produktordner>\bin\werkbank-lauf.exe`), which the system gives
/// (`GetModuleFileNameW`), never the environment. `None` when the path has no such two parents. It comes first on the `PATH` of
/// the container ([`Orte::rg`]): `pi` and `opencode` look for `rg` there before any folder that the agent writes (contract 1,
/// "rg aus dem Produkt").
#[must_use]
pub fn rg_ordner(programm: &str) -> Option<String> {
    eltern(eltern(programm)?).map(|p| format!(r"{p}\lib\rg"))
}

/// What the argv of the agent needs.
pub struct Agent<'a> {
    /// The harness of the start file.
    pub harness: &'a str,
    /// The program of the harness (`harness.<name>` of `lauf.json`; for `pi` the entry `cli.js`).
    pub programm: &'a Path,
    /// `programme.kind` of `lauf.json`, the starter; the product folder hangs off it.
    pub kind: &'a Path,
    /// The model of the start file.
    pub modell: &'a str,
    /// The effort of the start, if the start file and the settings give one.
    pub effort: Option<&'a str>,
    /// `pi` only: whether the recall shell ([`pi_recall`]) passed its check, so `-e <recall>` stands in the argv.
    pub recall: bool,
    /// `pi` only: the read-only folder `konfig` of the session, which the options of
    /// [`crate::harness::konfigschutz`] name.
    pub konfig: Option<&'a str>,
    /// The session options of the conversation ([`crate::gespraech_win::Wahl::optionen`]), last in the argv; empty for a start
    /// without one.
    pub sitzung: &'a [String],
}

/// The argv of the agent under Windows. `pi`: `[<bun>, --no-install, --config=<konfig>\bunfig.toml, --no-env-file,
/// <cli.js>, --no-extensions, -e, <shell>, (-e, <recall>), -e, builtin:mcp, --no-approve, --no-skills, (--no-session,)
/// --provider, wb-lokal, --model, <modell>, …]`: the options of Bun with those of [`crate::harness::PI_KONFIGSCHUTZ`]
/// (without `konfig` there is no argv), the options of the gate as under Linux (`crate::gate::pi_optionen`) right after
/// `cli.js`, then [`PI_WINDOWS_OPTIONEN`], the rest as `harness::argv` builds it. `opencode`: `harness::argv` with the program
/// of the configuration. `copilot`: the Unix form of `start::copilot_argv` without the option `--additional-mcp-config` and its
/// file, and without `--allow-tool`: under Windows copilot runs for conversation and planning only, without tools and without
/// the search tool (`crate::plattform::HINWEIS_COPILOT_WINDOWS`; decision of the orchestrator, 30.11.2026), so it needs no MCP
/// file; `--disable-builtin-mcps` stays. Then `--excluded-tools` with [`COPILOT_EINGEBAUTE_WERKZEUGE`]
/// ([`copilot_ohne_werkzeuge`]; decision of the orchestrator, 16.12.2026): without `--allow-tool` copilot would still ask the
/// person for a built-in tool and run it without the gate. Every other harness has no form under Windows yet: `None`, the start
/// ends with 69 `lauf.harness_fehlt`. The session options [`Agent::sitzung`] come last, as under Unix, for `copilot` after the
/// list, which ends at the session option, since that begins with `--` (decision of the orchestrator, 17.12.2026; alt: "for
/// `copilot` before `--excluded-tools`, whose list ends the argv"); a first session option without `--` or one that names
/// `--excluded-tools` gives `None`. `pi` without them gets [`PI_OHNE_GESPRAECH`].
#[must_use]
pub fn agent_argv(a: &Agent<'_>) -> Option<Vec<String>> {
    let argv = crate::harness::argv(
        a.harness,
        a.programm,
        a.modell,
        Path::new(""),
        &[],
        a.effort,
        a.sitzung,
    );
    match a.harness {
        "pi" => {
            let recall = if a.recall {
                Some(pi_recall(a.kind)?)
            } else {
                None
            };
            let (programm, rest) = argv.split_first()?;
            let mut v = vec![bun(a.kind)?];
            v.extend(BUN_OPTIONEN.map(str::to_owned));
            v.extend(crate::harness::schutz_optionen(
                &crate::harness::PI_KONFIGSCHUTZ,
                a.konfig?,
            ));
            v.push(programm.clone());
            v.extend(crate::gate::pi_optionen(
                &pi_huelle(a.kind)?,
                recall.as_deref(),
            ));
            v.extend(PI_WINDOWS_OPTIONEN.map(str::to_owned));
            if a.sitzung.is_empty() {
                v.push(PI_OHNE_GESPRAECH.to_owned());
            }
            v.extend_from_slice(rest);
            Some(v)
        }
        "opencode" => Some(argv),
        "copilot" => {
            let i = argv.iter().position(|x| x == MCP_OPTION)?;
            let mut v = argv;
            // the option and its file `@<path>`
            if !v.get(i + 1)?.starts_with('@') {
                return None;
            }
            v.remove(i);
            v.remove(i);
            if v.iter().any(|x| x == MCP_OPTION || x == "--allow-tool") {
                return None;
            }
            // the session options stay last, as under Unix; the list goes before them (decision of the orchestrator,
            // 17.12.2026)
            let k = v.len().checked_sub(a.sitzung.len())?;
            let sitzung = v.split_off(k);
            if sitzung.as_slice() != a.sitzung {
                return None;
            }
            // the list ends at the next word with `--`: a session option begins with it and never names the option itself
            if sitzung.first().is_some_and(|o| !o.starts_with("--")) {
                return None;
            }
            if sitzung.iter().any(|x| x == AUSSCHLUSS_OPTION) {
                return None;
            }
            let mut v = copilot_ohne_werkzeuge(v, &COPILOT_EINGEBAUTE_WERKZEUGE)?;
            v.extend(sitzung);
            Some(v)
        }
        _ => None,
    }
}

/// The option of copilot that names an MCP file of its own; the Windows form leaves it out ([`agent_argv`]).
pub const MCP_OPTION: &str = "--additional-mcp-config";

/// The option of copilot that takes tools away from the model ([`copilot_ohne_werkzeuge`]).
pub const AUSSCHLUSS_OPTION: &str = "--excluded-tools";

/// The variable that turns the automatic update of copilot off; under Windows it is `false` in every environment of copilot
/// ([`umgebung`]; finding 2 (a) of the review of 16.12.2026, decision of the orchestrator, 17.12.2026).
pub const COPILOT_AKTUALISIERUNG: &str = "COPILOT_AUTO_UPDATE";

/// The built-in tools of copilot 1.0.117 that the Windows form takes away (decision of the orchestrator, 16.12.2026): the
/// list is meant for the pilot version, whose program the start checks by [`COPILOT_WINDOWS_SHA256`]. That the code that runs
/// comes from that program rests on `COPILOT_AUTO_UPDATE=false`, the empty folder of versions in the folder of the container and
/// the new cache of the session (`super::sitzung::copilot_pkg_pruefen`, `super::sitzung::COPILOT_CACHE`); under Windows none of
/// them is measured (contract `start`, OPEN 84). alt: "the list hangs on exactly this version, the pilot version fixed by
/// [`COPILOT_WINDOWS_SHA256`]" (finding 2 of the review of 16.12.2026: the sum covers only the program, not the package it
/// extracts). The names stay the proven ones
/// until the measurement: the runtime names of table 1 of contract `gate`, section 4.1 (checked against the documentation of the
/// maker for the pilot version 1.0.116), `apply_patch` from the note below that table, and `lsp` (contract `start`,
/// "Konfigurationsorte von copilot", measured with 1.0.116). Whether 1.0.117 has more built-in tools is not proven in the
/// repository; the list holds only these names. alt: "The built-in tools of copilot 1.0.116 that the Windows form takes away",
/// "Whether 1.0.116 has more built-in tools is not proven in the repository".
pub const COPILOT_EINGEBAUTE_WERKZEUGE: [&str; 16] = [
    "view",
    "glob",
    "grep",
    "rg",
    "create",
    "edit",
    "str_replace_editor",
    "apply_patch",
    "bash",
    "powershell",
    "ask_user",
    "task",
    "web_fetch",
    "web_search",
    "update_todo",
    "lsp",
];

/// The argv `argv` of copilot under Windows with [`AUSSCHLUSS_OPTION`] and every name of `werkzeuge` at its end, so copilot runs
/// without tools and asks the person for none (A182; the gate has no hook there, contract `gate`, E3). `None` for an empty list
/// or an argv that names the option already: without the list there is no start (fail closed).
#[must_use]
pub fn copilot_ohne_werkzeuge(mut argv: Vec<String>, werkzeuge: &[&str]) -> Option<Vec<String>> {
    if werkzeuge.is_empty() || argv.iter().any(|x| x == AUSSCHLUSS_OPTION) {
        return None;
    }
    argv.push(AUSSCHLUSS_OPTION.to_owned());
    argv.extend(werkzeuge.iter().map(|w| (*w).to_owned()));
    Some(argv)
}

/// The argv of the starter in the form `geerbt` (contract `dienst`, section 21a point 5, Nachtrag 30.11.2026, point 2):
/// `<kind> --starter geerbt --einschluss <appcontainer> <ordner> <sitzung> <ports> -- <agent…>`, the ports joined by `,`.
#[must_use]
pub fn starter_argv(
    kind: &Path,
    appcontainer: &str,
    ordner: &str,
    sitzung: &str,
    ports: &[u16],
    agent: &[String],
) -> Vec<String> {
    let ports: Vec<String> = ports.iter().map(u16::to_string).collect();
    let mut v = vec![
        kind.to_string_lossy().into_owned(),
        "--starter".to_owned(),
        "geerbt".to_owned(),
        "--einschluss".to_owned(),
        appcontainer.to_owned(),
        ordner.to_owned(),
        sitzung.to_owned(),
        ports.join(","),
        "--".to_owned(),
    ];
    v.extend_from_slice(agent);
    v
}

/// The places the environment of the agent names.
pub struct Orte<'a> {
    /// The folder of Windows (`winsys::windows_ordner`), never from the environment.
    pub system: &'a str,
    /// The folder of the app container (`GetAppContainerFolderPath`).
    pub container: &'a str,
    /// `%LOCALAPPDATA%` of the person, unchanged (contract windows-einschluss, "Vorprobe V1", point 4).
    pub lokal: &'a str,
    /// The program folders of `lauf.json`.
    pub programmordner: &'a [String],
    /// The folder of `rg.exe` of the product ([`rg_ordner`]), first on `PATH`.
    pub rg: &'a str,
}

/// The exit of a cloud route for the environment of the agent (contract `modellweg`, 17a.10, points 2 and 10).
pub struct Ausgang<'a> {
    /// The session port of the exit.
    pub port: u16,
    /// The path of the copy of the CA certificate in the folder of the container.
    pub ca_kopie: &'a str,
}

/// The proxy of the exit for the harness (contract `modellweg`, 17a.10, point 2, "Der Schein am Ausgang"):
/// `http://wb:<schein>@127.0.0.1:<port>`. The `CONNECT` of the harness then carries the ticket in `Proxy-Authorization`.
#[must_use]
pub fn proxy(schein: &str, port: u16) -> String {
    format!("http://wb:{schein}@127.0.0.1:{port}")
}

/// The base address of the model path of the session for the harness: `http://127.0.0.1:<port>/v1`.
#[must_use]
pub fn basis(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1")
}

/// The environment of the agent (contract windows-einschluss, "Umgebung des Agenten" and "Vorprobe V1", point 4): empty but for
/// this list, `PATH` starting with the folder of `rg.exe` of the product. `harness` adds its own variables: `pi` the folder
/// `konfig` of its provider file and `einschluss::PI_UMGEBUNG` (`PI_OFFLINE`, `PI_TELEMETRY`, as under Unix), `opencode`
/// its configuration as text with the ticket as the key of its route and the search tool `such` ([`such_befehl`]) as its only
/// MCP server, and `OPENCODE_DISABLE_PROJECT_CONFIG=1`, so no file of the working folder names a server of its own; `copilot`
/// nothing of its own, and only with `ausgang`. Then the variables of the protection of its configuration
/// ([`crate::harness::konfigschutz`]) with `konfig` (`crate::harness::schutz_variablen`), then the
/// ticket of the run `schein` in the variables of the harness (`crate::schein::harness_umgebung`, contract `modellweg`,
/// 17a.3). With the exit of a cloud route `ausgang` also `HTTPS_PROXY` ([`proxy`]) and `NODE_EXTRA_CA_CERTS` on the copy of
/// the CA certificate (contract `modellweg`, 17a.10, points 2 and 10; contract windows-einschluss, "Umgebung des Agenten"); no
/// `HTTP_PROXY`. No other variable with access data; `SSH_AUTH_SOCK` never. `None` for a harness without a form, a container
/// folder without a drive, `pi` or `opencode` without `konfig`, `opencode` without `such`, or a ticket out of form.
// nine inputs: each harness takes its own part of them, and the function stays pure, so that no read of a file happens here
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn umgebung(
    harness: &str,
    orte: &Orte<'_>,
    port: u16,
    modell: &str,
    effort: Option<&str>,
    konfig: Option<&str>,
    such: Option<&[String]>,
    schein: &str,
    ausgang: Option<&Ausgang<'_>>,
) -> Option<Vec<(String, String)>> {
    let (laufwerk, pfad) = orte.container.split_at_checked(2)?;
    if !laufwerk.ends_with(':') || !pfad.starts_with('\\') {
        return None;
    }
    // the `rg.exe` of the product before anything else (contract 1, "rg aus dem Produkt")
    let mut path: Vec<String> = vec![orte.rg.to_owned()];
    path.extend(orte.programmordner.iter().cloned());
    path.push(format!(r"{}\System32", orte.system));
    path.push(format!(r"{}\System32\WindowsPowerShell\v1.0", orte.system));
    let mut v: Vec<(String, String)> = [
        ("PATH", path.join(";")),
        ("SystemRoot", orte.system.to_owned()),
        ("TEMP", format!(r"{}\Temp", orte.container)),
        ("TMP", format!(r"{}\Temp", orte.container)),
        ("USERPROFILE", orte.container.to_owned()),
        ("APPDATA", format!(r"{}\Roaming", orte.container)),
        ("LOCALAPPDATA", orte.lokal.to_owned()),
        ("HOMEDRIVE", laufwerk.to_owned()),
        ("HOMEPATH", pfad.to_owned()),
        (
            KEIN_ARBEITSORDNER_IM_PFAD.0,
            KEIN_ARBEITSORDNER_IM_PFAD.1.to_owned(),
        ),
    ]
    .map(|(n, w)| (n.to_owned(), w))
    .to_vec();
    match harness {
        "pi" => {
            v.push(("PI_CODING_AGENT_DIR".to_owned(), konfig?.to_owned()));
            // the same as under Unix: no network of pi itself, no telemetry
            v.extend(
                einschluss::PI_UMGEBUNG
                    .iter()
                    .map(|(n, w)| ((*n).to_owned(), (*w).to_owned())),
            );
        }
        "opencode" => {
            v.push((
                "OPENCODE_CONFIG_CONTENT".to_owned(),
                opencode_konfig(modell, effort, port, schein, such?)?,
            ));
            v.push(("OPENCODE_DISABLE_AUTOUPDATE".to_owned(), "1".to_owned()));
            v.push(("OPENCODE_DISABLE_MODELS_FETCH".to_owned(), "1".to_owned()));
            // a configuration of the working folder never names a server of its own (contract 1, "Kein zweiter Server mit
            // dem Namen such-mcp")
            v.push(("OPENCODE_DISABLE_PROJECT_CONFIG".to_owned(), "1".to_owned()));
        }
        // copilot runs only on a cloud route, through the exit: without the exit it has no environment. As under Unix
        // (`einschluss::profil`) it gets the placeholder in `COPILOT_GITHUB_TOKEN`, since without a token it holds itself for
        // not logged in and sends no request; the placeholder is no key, the holder sets the real one. Its automatic update stays
        // off, so it runs no newer version from a folder of versions (finding 2 (a) of the review of 16.12.2026; decision of the
        // orchestrator, 17.12.2026; as `profil::copilot_ohne_aktualisierung` under Linux; alt: no variable of its own)
        "copilot" if ausgang.is_some() => {
            v.push((
                "COPILOT_GITHUB_TOKEN".to_owned(),
                einschluss::COPILOT_PLATZHALTER.to_owned(),
            ));
            v.push((COPILOT_AKTUALISIERUNG.to_owned(), "false".to_owned()));
        }
        _ => return None,
    }
    // the variables of the protection of the configuration, with the folder `konfig` of the session
    if let Some(s) = crate::harness::konfigschutz(harness) {
        v.extend(crate::harness::schutz_variablen(s, konfig?));
    }
    // copilot under Windows takes its model with the account of the person at the holder, through the exit; it gets no ticket
    // in its variables (`konto`), only the one of the proxy below
    v.extend(crate::schein::harness_umgebung(
        harness,
        harness == "copilot",
        schein,
    )?);
    if let Some(a) = ausgang {
        v.push(("HTTPS_PROXY".to_owned(), proxy(schein, a.port)));
        v.push(("NODE_EXTRA_CA_CERTS".to_owned(), a.ca_kopie.to_owned()));
    }
    Some(v)
}

/// The text with exactly one place of the base address of the Unix form replaced by the session port. `None` unless the base
/// address stands exactly once.
fn mit_basis(text: &str, port: u16) -> Option<String> {
    (text.matches(crate::harness::LOKAL_BASIS).count() == 1)
        .then(|| text.replace(crate::harness::LOKAL_BASIS, &basis(port)))
}

/// `text` with exactly one place of `alt` replaced by `neu`. `None` unless `alt` stands exactly once.
fn einmal_ersetzen(text: &str, alt: &str, neu: &str) -> Option<String> {
    (text.matches(alt).count() == 1).then(|| text.replacen(alt, neu, 1))
}

/// The provider file of `pi` (`models.json` in `PI_CODING_AGENT_DIR`): the file of the Unix form with the session port, its key
/// the reference `$OPENAI_API_KEY` ([`crate::schein::PI_SCHLUESSEL`]) in place of the placeholder. pi resolves it from its
/// environment, which carries the ticket; the ticket itself never stands in the file.
#[must_use]
pub fn pi_anbieter(modell: &str, denkt: bool, port: u16) -> Option<String> {
    einmal_ersetzen(
        &mit_basis(&crate::harness::pi_anbieter(modell, denkt), port)?,
        &format!("\"apiKey\":\"{}\"", crate::harness::PI_PLATZHALTER),
        &format!("\"apiKey\":\"{}\"", crate::schein::PI_SCHLUESSEL),
    )
}

/// The command of the search tool of the session under Windows (contract 1, Windows step 8; contract such-socket/windows,
/// section 6): `[<such-mcp.exe>, "--socket", <pipe>]`. `None` unless `pipe` has the form of [`super::hilfe::such_pipe`]
/// (`\\.\pipe\wb-such-` and 32 lower-case hex characters) and the program is a path of text.
#[must_use]
pub fn such_befehl(programm: &Path, pipe: &str) -> Option<Vec<String>> {
    let zufall = pipe.strip_prefix(r"\\.\pipe\wb-such-")?;
    if super::hilfe::such_pipe(zufall).as_deref() != Some(pipe) {
        return None;
    }
    Some(vec![
        programm.to_str()?.to_owned(),
        "--socket".to_owned(),
        pipe.to_owned(),
    ])
}

/// The MCP file of `pi` under Windows (`mcp.json` in `PI_CODING_AGENT_DIR`): the search tool of the session `such`
/// ([`such_befehl`]) as the only server `such-mcp`, its program as `command`, the rest as `args`, with `exposure` `direct`,
/// as `crate::harness::pi_mcp` under Unix. `None` for an empty command: without the pipe there is no file.
#[must_use]
pub fn pi_mcp(such: &[String]) -> Option<String> {
    use einstellungen::json::text_schreiben;
    let (programm, args) = such.split_first()?;
    let args: Vec<String> = args.iter().map(|a| text_schreiben(a)).collect();
    Some(format!(
        "{{\"mcpServers\":{{\"such-mcp\":{{\"command\":{},\"args\":[{}],\"exposure\":\"direct\"}}}}}}\n",
        text_schreiben(programm),
        args.join(",")
    ))
}

/// The configuration of `opencode` (`OPENCODE_CONFIG_CONTENT`): the text of the Unix form with the session port, the ticket
/// `schein` as `options.apiKey` of its provider and the search tool of the session `such` ([`such_befehl`]) as its only MCP
/// server, without the final LF. The text goes only into the environment, never into a file. `None` for a ticket out of
/// form or an empty command: without the pipe there is no configuration.
#[must_use]
pub fn opencode_konfig(
    modell: &str,
    effort: Option<&str>,
    port: u16,
    schein: &str,
    such: &[String],
) -> Option<String> {
    if !crate::schein::form(schein) || such.is_empty() {
        return None;
    }
    let eintrag = format!("\"baseURL\":\"{}\"", basis(port));
    einmal_ersetzen(
        &mit_basis(
            crate::harness::opencode_konfig_befehl(modell, effort, Some(such)).trim_end(),
            port,
        )?,
        &eintrag,
        &format!("{eintrag},\"apiKey\":\"{schein}\""),
    )
}

/// The line of the report once the process of the starter is there (contract 1, "Meldung an den Dienst": exactly once
/// `laeuft\n`, 7 bytes, as the first line), the same bytes as `anfordern::LAEUFT` under Unix.
pub const LAEUFT: &[u8] = b"laeuft\n";

/// The process of the starter: `argv[0]` with the arguments `argv[1..]` in the folder `ordner`, with an environment that is
/// empty but for `umgebung` ([`umgebung`]). Nothing of the own environment passes: an inherited `PI_CODING_AGENT_DIR` or
/// another variable that moves the configuration of the harness never reaches the starter or the agent, and the list
/// holds the own value. `None` for an empty `argv`.
#[must_use]
pub fn starter_befehl(
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
) -> Option<std::process::Command> {
    let (programm, rest) = argv.split_first()?;
    let mut befehl = std::process::Command::new(programm);
    befehl
        .args(rest)
        .current_dir(ordner)
        .env_clear()
        .envs(umgebung.iter().map(|(n, w)| (n, w)));
    Some(befehl)
}

/// The start of the starter: the calls of the system step 8 needs.
pub trait StarterSystem {
    /// The started process of the starter, held in its job: dropping it ends every process of the job.
    type Starter;

    /// Starts `argv[0]` with the arguments `argv[1..]` in the folder `ordner` and an environment that is empty but for
    /// `umgebung`; the agent gets both from the starter (contract `dienst`, section 21a point 5, "Ablauf"). Standard input,
    /// output and error are those of this program: the agent talks to the person in the same terminal. `None` for every
    /// error and for an empty `argv`.
    ///
    /// With `marke` (`pi`) the starter also gets the channel of the mark (addendum "Kanal der Marke",
    /// `rust/spec/start/marke-kanal.md`, section 5 point 1): the read end of a new pipe that holds exactly the bytes of `marke` and
    /// whose write end is closed before the start, named by the value of its handle in [`MARKE_VARIABLE`]. The starter then
    /// inherits this read end and the standard handles and nothing else. The value itself stands in no environment.
    ///
    /// The starter starts suspended in a job of its own with `KILL_ON_JOB_CLOSE` and without a way out, nested in the job this
    /// program inherited, and goes on only once it is in it (`winsys::im_job_starten`, as the helpers of steps 7a and 7b). Only
    /// this program holds the handle of the job; the agent the starter makes comes into the job too. When this program ends,
    /// also hard, the system closes the handle and ends the starter and the agent, whether or not the service closes the job
    /// of the session (decision of the orchestrator, 13.12.2026). A starter that cannot be laid into its job ends before it
    /// ran: `None`.
    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        marke: Option<&str>,
    ) -> Option<Self::Starter>;

    /// Waits for the end of the starter and gives its exit code. `None` when there is none. The job of the starter closes
    /// afterwards: a process of it that is still there ends.
    fn starter_warten(&self, starter: Self::Starter) -> Option<i32>;

    /// Waits at most `frist` for the mark of loading at `pfad`: a regular file, opened without following a reparse point, whose
    /// content is exactly `wert`. A folder, a junction, a link or another content is no mark. `true` once it is there; the mark
    /// is then removed (best effort). `false` when the deadline passes without it.
    fn marke_abwarten(&self, pfad: &Path, wert: &str, frist: std::time::Duration) -> bool;

    /// Ends the process of the starter (best effort).
    fn starter_beenden(&self, starter: &mut Self::Starter);
}

/// The deadline for the mark of loading of the shell of `pi` (contract `start`, step 8 under Windows; the protection against
/// malware of the system may hold the first load of the shell for some seconds).
pub const MARKE_FRIST: std::time::Duration = std::time::Duration::from_secs(10);

/// How often the start asks the platform service to end the run without its mark of loading.
pub const LAUF_ENDE_VERSUCHE: usize = 3;

/// The mark of loading of the shell of `pi` under Windows: the shell lays the file `pfad` with the content `wert` once pi took
/// its handler (contract `gate`, section 9, version 3 of the shell). `wert` is a one-time value of 32 lower-case hex
/// characters; it goes to the preloader of the shell through the channel of the mark, whose handle [`MARKE_VARIABLE`] names
/// ([`StarterSystem::starter_starten`]), and never into an environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marke {
    /// `<folder of the container>\Temp\wb-gate-<wert>`, in the temp folder of the agent.
    pub pfad: String,
    /// The one-time value.
    pub wert: String,
    /// The session of the run, for `lauf_ende` at the platform service.
    pub sitzung: String,
}

/// The name of the variable that carries the one-time value of [`Marke`] to the shell.
pub use einschluss::MARKE_VARIABLE;

/// The mark of loading of `pi` and the connection of step 6c, with which the start ends the run without it.
pub struct Ladeprobe<'a, W> {
    /// The mark.
    pub marke: &'a Marke,
    /// The connection to the control pipe of the platform service.
    pub steuer: &'a mut W,
}

/// The request `lauf_ende` for the session `sitzung` (contract windows-einschluss, table of the control pipe): the platform
/// service closes the job of the run, and every process of it ends.
#[must_use]
pub fn lauf_ende_zeile(sitzung: &str) -> String {
    serde_json::json!({"op": "lauf_ende", "sitzung": sitzung}).to_string()
}

/// The code of the starter when the platform service did not confirm that the job of the run emptied by itself (contract `dienst`,
/// section 21a point 9): the enclosure ended the run, or the answer `leer` of `lauf_zustand` is missing. A process of the container
/// may then still live. Every other code comes only after `leer`, which the platform service sets only once no process of the
/// job is left (contract windows-einschluss, "Nachtrag 30.11.2026", `ActiveProcesses` 0).
pub const STARTER_EINSCHLUSS: i32 = 125;

/// How the start under Windows ends: with a fault before the agent, or with the exit code of the starter, which ends with
/// the code of the agent (contract `dienst`, section 21a point 5) or with its own fault after `lauf_start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ende {
    /// A fault before the process of the starter was there.
    Fehler(crate::fehler::Fehler),
    /// The exit code of the starter.
    Agent(i32),
}

/// Step 8 under Windows: starts the starter in the working folder `ordner`. Without a process the start ends with 69 `lauf.harness_fehlt`, as an `exec`
/// that fails under Unix; the line of the fault then goes to the service as with every other fault. With a process the
/// line `laeuft` goes to the service at once and the connection closes (decision of the track, 04.12.2026, point 3). The
/// program then waits for the starter and ends with its code; a starter without a code is 70 `lauf.intern`.
///
/// With `ladeprobe` (`pi`) the program first waits at most [`MARKE_FRIST`] for the mark of loading of the shell of the gate,
/// before `laeuft`, as the pre-run under Unix comes before it. Without the mark it asks the platform service to end the run
/// (`lauf_ende`, up to [`LAUF_ENDE_VERSUCHE`] times until it answers), ends the starter, waits for it and ends with 69
/// `lauf.harness_fehlt`, whose line goes to the service.
///
/// The second value says whether no process of the job of the run can live any more, so the files of the session may go
/// ([`super::sitzung::raeumen`]): `true` when the starter did not come into being, or when it ended with a code other than
/// [`STARTER_EINSCHLUSS`]; `false` after 125, for a starter without a code, and without the mark of loading.
pub fn uebergeben<S, K, W>(
    sys: &S,
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
    klient: Option<K>,
    ladeprobe: Option<Ladeprobe<'_, W>>,
) -> (Ende, bool)
where
    S: StarterSystem,
    K: super::Meldeweg,
    W: super::steuer::Steuerweg,
{
    let fehler = |klient: Option<K>| {
        let f = crate::fehler::Fehler::HarnessFehlt;
        if let Some(mut k) = klient {
            let _ = super::fehler_melden(&mut k, &f);
        }
        Ende::Fehler(f)
    };
    let wert = ladeprobe.as_ref().map(|p| p.marke.wert.as_str());
    let Some(mut starter) = sys.starter_starten(argv, ordner, umgebung, wert) else {
        return (fehler(klient), true);
    };
    if let Some(p) = ladeprobe
        && !sys.marke_abwarten(Path::new(&p.marke.pfad), &p.marke.wert, MARKE_FRIST)
    {
        let zeile = lauf_ende_zeile(&p.marke.sitzung);
        let _ = (0..LAUF_ENDE_VERSUCHE).find(|_| p.steuer.anfrage(zeile.as_bytes()).is_some());
        sys.starter_beenden(&mut starter);
        let _ = sys.starter_warten(starter);
        return (fehler(klient), false);
    }
    if let Some(mut k) = klient {
        k.schreiben(LAEUFT);
    }
    match sys.starter_warten(starter) {
        Some(code) => (Ende::Agent(code), code != STARTER_EINSCHLUSS),
        None => (Ende::Fehler(crate::fehler::Fehler::Intern), false),
    }
}

#[cfg(test)]
mod tests;
