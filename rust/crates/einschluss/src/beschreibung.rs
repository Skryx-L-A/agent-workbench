//! The typed description of an enclosure: what the session may see, and nothing else.

use std::path::{Path, PathBuf};

use crate::fehler::Fehler;

/// Where the socket of the search process of the session stands inside the enclosure (contract 4).
pub const GAST_SUCH_SOCKET: &str = "/run/brain/such.sock";

/// Where the socket of the worker request stands inside the enclosure, when the session has one (contract 1, "Worker
/// anfordern"): the agent reaches the holding process of "Lauf starten" there, never the service.
pub const GAST_ANFORDERN_SOCKET: &str = "/run/brain/anfordern.sock";

/// Where the socket of the report channel of the gate stands inside the enclosure, when the session has one (contract
/// 1, "Meldekanal des Gate"): the gate of `copilot` sends its lines there, to the service. Its folder is never mounted.
pub const GAST_GATE_SOCKET: &str = "/run/brain/gate.sock";

/// Where the socket of the MCP hub of the session stands inside the enclosure, when the session has one (contract `dienst`,
/// Nachtrag 18.12.2026 "MCP-Hub je Sitzung", point 6; Linux only). Its folder is never mounted.
pub const GAST_MCP_SOCKET: &str = "/run/werkbank/mcp.sock";

/// Where the socket of the model path stands inside the enclosure, when the session has one. The bridge that listens
/// on it is not part of this crate (see [`crate::erweiterung`]).
pub const GAST_MODELL_SOCKET: &str = "/run/brain/modell.sock";

/// Where the program of the forwarder stands inside the enclosure (one file; its folder is not mounted).
pub const GAST_WEITER: &str = "/run/brain/weiter";

/// The first harness of the cloud route that this crate knows. Its environment gets the three variables of [`Cloud`].
pub const HARNESS_COPILOT: &str = "copilot";

/// The second harness of the cloud route (Claude Code). With a [`Cloud`] its environment gets `HTTPS_PROXY` and the
/// variables of [`CLAUDE_UMGEBUNG`].
pub const HARNESS_CLAUDE: &str = "claude";

/// The fixed stand-in for the key of [`HARNESS_CLAUDE`]. Claude Code sends it as `authorization: Bearer`; the model path
/// outside drops that header and the holder puts the real one in its place (contract 1, "Konfigurationsorte von
/// claude"). The real key never enters the enclosure.
pub const CLAUDE_PLATZHALTER: &str = "wb-ohne-schluessel";

/// The fixed variables of [`HARNESS_CLAUDE`] with a [`Cloud`]: the stand-in, no update and no traffic beside the model.
/// `ANTHROPIC_AUTH_TOKEN` and not `ANTHROPIC_API_KEY`: the second one makes an interactive session ask whether to use it.
pub const CLAUDE_UMGEBUNG: [(&str, &str); 3] = [
    ("ANTHROPIC_AUTH_TOKEN", CLAUDE_PLATZHALTER),
    ("DISABLE_AUTOUPDATER", "1"),
    ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
];

/// The MCP file of [`HARNESS_CLAUDE`] below the home: the search tool of the session as the only server. "Lauf starten"
/// writes it outside and names it in the argv; the enclosure binds it read-only ([`DATEI_ZIELE`]).
pub const CLAUDE_MCP_ZIEL: &str = ".claude/wb-mcp.json";

/// The settings file of [`HARNESS_CLAUDE`] below the home. Claude Code runs `hooks`, `statusLine` and `apiKeyHelper` from
/// it. "Lauf starten" writes it as `{}` outside, and the enclosure binds it read-only ([`DATEI_ZIELE`]).
pub const CLAUDE_EINSTELLUNGEN_ZIEL: &str = ".claude/settings.json";

/// The place of the managed settings of [`HARNESS_CLAUDE`] inside the enclosure: they carry the hook of the gate, and no
/// setting of the home or the working folder loosens them (contract 1, "Konfigurationsorte von claude").
pub const CLAUDE_VERWALTET_ZIEL: &str = "/etc/claude-code/managed-settings.json";

/// The port of the forwarder on the own loopback of the enclosure. The harness reaches the outside only through it.
pub const WEITER_PORT: u16 = 8402;

/// The port of the forwarder of the local route on the own loopback of the enclosure (contract 1, E5): the harness
/// reaches the model path of the session there, and nothing else.
pub const LOKAL_PORT: u16 = 11434;

/// The harness of the local route that this crate knows. Its environment gets the two variables of [`PI_UMGEBUNG`].
pub const HARNESS_PI: &str = "pi";

/// The fixed variables of the harness [`HARNESS_PI`] (contract 1, start form of `pi`). The values live in this crate;
/// the input never carries them.
pub const PI_UMGEBUNG: [(&str, &str); 2] = [("PI_OFFLINE", "1"), ("PI_TELEMETRY", "0")];

/// The local harness `opencode` (decision of the operator, 27.11.2026). Its environment gets the variables of
/// [`OPENCODE_UMGEBUNG`] and [`OPENCODE_ORDNER`].
pub const HARNESS_OPENCODE: &str = "opencode";

/// The name of the state folder of [`HARNESS_OPENCODE`] below the home. opencode keeps its state in four XDG folders;
/// the enclosure puts all four below this one folder ([`OPENCODE_ORDNER`]). It is not `.opencode`: opencode reads
/// `<home>/.opencode` as a folder of settings (measured with opencode 1.19.5, contract 1).
pub const OPENCODE_ZUSTAND: &str = ".opencode-sitzung";

/// The folder of settings `<home>/.opencode` of [`HARNESS_OPENCODE`]. opencode 1.19.5 reads `opencode.json` there even with
/// `OPENCODE_DISABLE_PROJECT_CONFIG=1`, and its `mcp` entry `such-mcp` replaces the search tool of the session (measured,
/// contract 1). So the profile of opencode makes it a tmpfs with mode 0500 that holds only [`OPENCODE_HEIM_GITIGNORE`] and
/// mounts it read-only right after the home: no process of the session can put a file there, and as a mount point it
/// can be neither removed nor renamed.
pub const OPENCODE_HEIM_ORDNER: &str = ".opencode";

/// The mode of [`OPENCODE_HEIM_ORDNER`].
pub const OPENCODE_HEIM_MODUS: &str = "0500";

/// The one entry of [`OPENCODE_HEIM_ORDNER`]: a link to `/dev/null`. opencode 1.19.5 writes `.gitignore` into each folder
/// of settings that lacks one and ends with "Unexpected error" when it cannot (`FileSystem.writeFile`, measured in a
/// read-only empty folder); with the link it starts and finds nothing to read.
pub const OPENCODE_HEIM_GITIGNORE: &str = ".gitignore";

/// The XDG variables of [`HARNESS_OPENCODE`], as (variable, folder below `<home>/`[`OPENCODE_ZUSTAND`]). The values
/// follow from the home; the input never carries them.
pub const OPENCODE_ORDNER: [(&str, &str); 4] = [
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_STATE_HOME", "state"),
    ("XDG_CACHE_HOME", "cache"),
];

/// The fixed variables of [`HARNESS_OPENCODE`] (contract 1, start form of `opencode`, measured with 1.19.5): no update,
/// no model list and no language server from the net; no settings, plugins, agents, skills or instructions from the
/// working folder or from the files of Claude Code; and the conversation in its own folder below the data folder
/// (`gespraech`, the place of [`GESPRAECH_ORTE`]), apart from the snapshot of opencode, which runs git with its own
/// configuration and so never passes to a later session. Each of them is required in a profile of opencode.
/// `OPENCODE_DISABLE_PROJECT_CONFIG` is required also with the shell of the gate: without it a plugin of the working
/// folder runs its own code (decision of the orchestrator, 04.12.2026). `OPENCODE_CONFIG_CONTENT` switches language servers
/// and formatters off, which would run a program of the working folder outside the shell of the agent: opencode reads it
/// after the configuration of the working folder, so it holds even without the switch of the working folder (measured
/// with 1.19.5 and 2.3.2).
pub const OPENCODE_UMGEBUNG: [(&str, &str); 8] = [
    ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
    ("OPENCODE_DISABLE_MODELS_FETCH", "1"),
    ("OPENCODE_DISABLE_LSP_DOWNLOAD", "1"),
    ("OPENCODE_DISABLE_PROJECT_CONFIG", "1"),
    ("OPENCODE_DISABLE_CLAUDE_CODE", "1"),
    ("OPENCODE_DISABLE_EXTERNAL_SKILLS", "1"),
    ("OPENCODE_DB", "gespraech/opencode.db"),
    ("OPENCODE_CONFIG_CONTENT", OPENCODE_INHALT),
];

/// The value of `OPENCODE_CONFIG_CONTENT` in [`OPENCODE_UMGEBUNG`]: no language server, no formatter and no snapshot. The
/// snapshot runs git over the working folder, and a program named in a setting of git would run outside the shell of the
/// agent; opencode 1.19.5 reads `snapshot`, 2.3.2 `snapshots`, and each takes both names (measured with `debug config`).
pub const OPENCODE_INHALT: &str =
    "{\"lsp\":false,\"formatter\":false,\"snapshot\":false,\"snapshots\":false}";

/// `OPENCODE_PURE=1`: no external plugin at all. A profile of [`HARNESS_OPENCODE`] carries it, unless it is the run
/// with the shell of the gate: a data file at [`OPENCODE_KONFIG_ZIEL`] ([`Daten`]). With `OPENCODE_PURE=1` opencode
/// 1.19.5 does not load the plugin of the shell (measured). Decision of the orchestrator, 04.12.2026: the variable
/// drops only for the run with the shell, otherwise it stays.
pub const OPENCODE_PURE: (&str, &str) = ("OPENCODE_PURE", "1");

/// The place of the configuration of the installation for [`HARNESS_OPENCODE`] inside the enclosure. opencode 1.19.5
/// reads a plugin of the system from `plugin` in this file, not from the folder `plugins` beside it (measured).
pub const OPENCODE_KONFIG_ZIEL: &str = "/etc/opencode/opencode.json";

/// The lock file of the configuration folder of [`HARNESS_OPENCODE`] below the home, for the run with the shell of the
/// gate: a file of the description ([`Datei`], bound read-only) with exactly [`OPENCODE_SPERRE_INHALT`]. With it and an
/// empty [`OPENCODE_MODULE`] opencode 1.19.5 takes the dependency of a plugin as installed and does not wait for npm
/// (70 506 ms without, 164 ms with, measured without network). Never without the shell.
pub const OPENCODE_SPERRE: &str = ".opencode-sitzung/config/opencode/package-lock.json";

/// The content of [`OPENCODE_SPERRE`].
pub const OPENCODE_SPERRE_INHALT: &str =
    "{\"packages\": {\"\": {\"dependencies\": {\"@opencode-ai/plugin\": \"1.19.5\"}}}}\n";

/// The empty folder `node_modules` of the configuration folder of [`HARNESS_OPENCODE`] below the home, made by the
/// profile (`--perms 0700 --dir`) in the run with the shell of the gate only (see [`OPENCODE_SPERRE`]).
pub const OPENCODE_MODULE: &str = ".opencode-sitzung/config/opencode/node_modules";

/// The link `.gitignore` to `/dev/null` in the configuration folder of [`HARNESS_OPENCODE`] below the home, made by the
/// profile in every run of opencode. The folder is read-only ([`KONFIG_MASKEN`]), and opencode 1.19.5 ends when it cannot
/// write `.gitignore` into a folder of settings that lacks one (as for [`OPENCODE_HEIM_GITIGNORE`]).
pub const OPENCODE_KONFIG_GITIGNORE: &str = ".opencode-sitzung/config/opencode/.gitignore";

/// The settings file of [`HARNESS_PI`] below the home. pi reads `shellCommandPrefix` and `shellPath` there at the start
/// and at each reload; the prefix runs before every command of the tool `bash`, and the gate never sees it. "Lauf starten"
/// writes it as `{}` outside, and the enclosure binds it read-only ([`DATEI_ZIELE`]).
pub const PI_EINSTELLUNGEN_ZIEL: &str = ".pi/agent/settings.json";

/// The file of keys of [`HARNESS_PI`] below the home. pi 1.6.1 and 1.7.0 read it at the start, before `models.json`, and
/// run a key that begins with `!` as a command of the shell when they need the key (measured: the command ran with
/// `--no-extensions`). "Lauf starten" writes it as `{}` outside, and the enclosure binds it read-only ([`DATEI_ZIELE`]);
/// pi starts with it unchanged (measured).
pub const PI_SCHLUESSEL_ZIEL: &str = ".pi/agent/auth.json";

/// The folder of programs of [`HARNESS_PI`] below the home: pi 1.6.1 and 1.7.0 take `rg` and `fd` from there before the
/// `PATH`, and they put the folder in front of the `PATH` of the tool `bash`. The profile makes it an empty read-only
/// mount point ([`KONFIG_MASKEN`]).
pub const PI_PROGRAMMORDNER: &str = ".pi/agent/bin";

/// The folder of programs of [`HARNESS_OPENCODE`] below the home, `$XDG_CACHE_HOME/opencode/bin`: opencode 1.19.5 and 2.3.2
/// take `rg` from the `PATH` first and from there second, for their tools `grep` and `glob` (read in the program text). The
/// profile makes it an empty read-only mount point ([`KONFIG_MASKEN`]), so no `rg` of the agent stands there. Without `rg`
/// in the `PATH`, opencode tries to download it at the first call of such a tool, not at its start; the download fails in
/// the own network space of the profile, and the tool reports an error.
pub const OPENCODE_PROGRAMMORDNER: &str = ".opencode-sitzung/cache/opencode/bin";

/// The places below the home from which a harness loads executable configuration (plugins, settings, programs) and which
/// the profile makes empty read-only mount points, as (harness, place): a tmpfs with mode [`KONFIG_MASKE_MODUS`] after
/// the state folder, the read-only files and links of the harness in it, then `--remount-ro` of the place. No process of
/// the session can put a file there, and a mount point can be neither removed nor renamed. For `opencode` it is
/// `XDG_CONFIG_HOME` (measured with 1.19.5: a plugin there runs in the process of the shell of the gate and can undo it;
/// read-only, every attempt to put one there ends with `Read-only file system`, and opencode starts), and its folder of
/// programs ([`OPENCODE_PROGRAMMORDNER`]); for `pi` its folder of programs ([`PI_PROGRAMMORDNER`]).
pub const KONFIG_MASKEN: [(&str, &str); 3] = [
    (HARNESS_OPENCODE, ".opencode-sitzung/config"),
    (HARNESS_OPENCODE, OPENCODE_PROGRAMMORDNER),
    (HARNESS_PI, PI_PROGRAMMORDNER),
];

/// The mode of each place of [`KONFIG_MASKEN`].
pub const KONFIG_MASKE_MODUS: &str = "0500";

/// The places of [`KONFIG_MASKEN`] of `harness`, relative to the home.
pub fn konfig_masken(harness: &str) -> impl Iterator<Item = &'static str> + '_ {
    KONFIG_MASKEN
        .iter()
        .filter(move |(h, _)| *h == harness)
        .map(|(_, ort)| *ort)
}

/// The place of the policy of the gate for [`HARNESS_COPILOT`] inside the enclosure. copilot loads a policy file only
/// when it belongs to uid 0 inside and is writable for no one else (measured with 1.0.116); so the profile of copilot
/// runs as uid 0 inside ([`WURZEL_HARNESS`]) and binds the file with mode 0644 from a descriptor.
pub const COPILOT_POLICY_ZIEL: &str = "/etc/github-copilot/policy.d/wb-gate.json";

/// The place of the managed settings of [`HARNESS_COPILOT`] inside the enclosure, its second data file after the
/// policy. copilot reads them from this file only and lets no user, folder or plugin setting loosen them: they lock the
/// hooks, agents and extensions of the home, the working folder and the plugins, admit the search tool as the only MCP
/// server and block every plugin install, while the hooks of the policy keep running (measured with 1.0.116, contract 1,
/// "Konfigurationsorte von copilot").
pub const COPILOT_VERWALTET_ZIEL: &str = "/etc/github-copilot/managed-settings.json";

/// The MCP file of [`HARNESS_COPILOT`] below the home (`copilot mcp add` writes there). copilot 1.0.116 starts every server
/// of it without the trust of a folder. "Lauf starten" writes it as `{"mcpServers":{}}` outside, and the enclosure binds it
/// read-only ([`DATEI_ZIELE`]); `copilot mcp add` of the agent then fails, and copilot starts with it unchanged
/// (measured, contract 1, "Konfigurationsorte von copilot").
pub const COPILOT_MCP_KONFIG_ZIEL: &str = ".copilot/mcp-config.json";

/// The file of language servers of [`HARNESS_COPILOT`] below the home: copilot 1.0.116 starts a server of it at the first
/// use of a file of its kind. Written as `{"lspServers":{}}` and bound read-only like [`COPILOT_MCP_KONFIG_ZIEL`].
pub const COPILOT_LSP_KONFIG_ZIEL: &str = ".copilot/lsp-config.json";

/// The settings file of [`HARNESS_COPILOT`] below the home. copilot 1.0.116 runs `statusLine.command` from it in every
/// interactive session, and reads `bashEnv`, `hooks`, `experimental` and the places of skills and plugins there.
/// "Lauf starten" writes it as `{}` outside, and the enclosure binds it read-only like [`COPILOT_MCP_KONFIG_ZIEL`]; copilot
/// starts with it, and writing it fails (measured, contract 1, "Konfigurationsorte von copilot").
pub const COPILOT_EINSTELLUNGEN_ZIEL: &str = ".copilot/settings.json";

/// The folder of versions of [`HARNESS_COPILOT`] below the home. copilot 1.0.116 loads a newer version from there at its
/// start when its automatic update is on (measured). Against a version of a former run the empty state folder protects
/// (the precheck refuses a state folder with any entry); inside the session the enclosure lays an empty read-only tmpfs
/// over it, so the agent can neither write into it nor rename it (a mount point).
pub const COPILOT_PKG_ZIEL: &str = ".copilot/pkg";

/// The data files of a harness, as (harness, place inside the enclosure): a file of the installation whose content the
/// starter reads and binds read-only with mode 0644 from a descriptor ([`Daten`], [`DATEN_FD`]). No other place and
/// no other harness is allowed. What the files hold comes with the policy and the shell of the gate, and for copilot
/// with its managed settings.
pub const DATEN_ZIELE: [(&str, &str); 4] = [
    (HARNESS_COPILOT, COPILOT_POLICY_ZIEL),
    (HARNESS_COPILOT, COPILOT_VERWALTET_ZIEL),
    (HARNESS_OPENCODE, OPENCODE_KONFIG_ZIEL),
    (HARNESS_CLAUDE, CLAUDE_VERWALTET_ZIEL),
];

/// The most data files one description holds: the most places of [`DATEN_ZIELE`] that one harness has. The profile
/// allows a place only for its own harness and none twice, so the data files of a description take at most the
/// descriptors [`DATEN_FD`] to [`DATEN_FD`]` + DATEN_JE_BESCHREIBUNG - 1`.
pub const DATEN_JE_BESCHREIBUNG: usize = daten_je_harness_hoechstens();

/// The largest number of places of [`DATEN_ZIELE`] that belong to one harness.
const fn daten_je_harness_hoechstens() -> usize {
    let mut hoechstens = 0;
    let mut i = 0;
    while i < DATEN_ZIELE.len() {
        let mut zahl = 0;
        let mut j = 0;
        while j < DATEN_ZIELE.len() {
            if text_gleich(DATEN_ZIELE[i].0, DATEN_ZIELE[j].0) {
                zahl += 1;
            }
            j += 1;
        }
        // mutants: daten_hoechstens
        if zahl > hoechstens {
            hoechstens = zahl;
        }
        i += 1;
    }
    hoechstens
}

/// `true` when both texts hold the same bytes (a comparison that also runs at compile time).
const fn text_gleich(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The descriptor of the first data file in the call of `bwrap`; the next file takes the next number. Below it stand
/// the description (3), the report (4) and the lifeline (5).
pub const DATEN_FD: i32 = 6;

/// The most bytes of one data file.
pub const DATEN_MAX: u64 = 16_384;

/// The harnesses whose profile runs as uid 0 and gid 0 inside its user namespace (`--uid 0 --gid 0`): only
/// [`HARNESS_COPILOT`], for the owner check of its policy (decision of the orchestrator, 04.12.2026). The capability
/// sets stay empty (`--cap-drop ALL`), and no further user namespace can be made (`--disable-userns`).
pub const WURZEL_HARNESS: [&str; 1] = [HARNESS_COPILOT];

/// One data file of the harness: its content is bound read-only with mode 0644 at a fixed place of [`DATEN_ZIELE`].
/// The starter reads the source right before the call of `bwrap` and hands the content over on a descriptor; the
/// owner of the source on the host does not reach the enclosure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Daten {
    /// The file on the host: a regular file (no link), owned by root or the own user, not writable for group or
    /// others, at most [`DATEN_MAX`] bytes, outside every folder the harness can write.
    pub quelle: PathBuf,
    /// The place inside the enclosure, one of [`DATEN_ZIELE`] for the harness.
    pub ziel: PathBuf,
}

/// The value of an XDG variable of [`HARNESS_OPENCODE`] for the home `heim`: `<heim>/.opencode-sitzung/<folder>`.
#[must_use]
pub fn opencode_ordner(heim: &Path, ordner: &str) -> PathBuf {
    crate::pfad::gast_pfad(&crate::pfad::gast_pfad(heim, OPENCODE_ZUSTAND), ordner)
}

/// The folders between the home and the protected places of a harness, as (harness, place below the home), each after
/// its parent. A read-only mount below a writable folder is not safe: the agent cannot rename the mount point itself
/// (`EBUSY`), but it can rename the folder above it and put a folder of its own with its own files at the same place
/// (measured with bwrap 0.12.0). So each of these folders is a mount point: the state folder where it is one, otherwise
/// a tmpfs of its own, writable, empty at the start, and neither renamable nor removable. For `pi` they are `.pi` and
/// `.pi/agent`, above its files of [`DATEI_ZIELE`]; `pi` reads its file of keys again before each request to the model
/// when the file at the place has changed (read and measured with pi 1.6.1 and 1.7.0). The folders above the package of
/// copilot follow from its place and are not listed here (`profil::kettenorte`).
pub const KETTEN: [(&str, &str); 2] = [(HARNESS_PI, ".pi"), (HARNESS_PI, ".pi/agent")];

/// The places of [`KETTEN`] of `harness`, relative to the home, each after its parent.
pub fn ketten(harness: &str) -> impl Iterator<Item = &'static str> + '_ {
    KETTEN
        .iter()
        .filter(move |(h, _)| *h == harness)
        .map(|(_, ort)| *ort)
}

/// The links of a chain ([`KETTEN`]) that lie inside the state folder and in which the harness writes much, as (harness,
/// place below the home), each after its parent: each becomes a mount point as a bind of the same folder of the state
/// folder onto itself, on the disk and without a limit of size, not as a tmpfs. `bwrap` resolves the source of a bind
/// before every step (measured with 0.12.0: `Can't find source path` after `--dir`), so the starter makes these folders in
/// the empty state folder after its check and before the test run. For `opencode` the two folders above its folder of
/// programs ([`OPENCODE_PROGRAMMORDNER`]): its `XDG_CACHE_HOME` and `opencode` in it, where it keeps its models and
/// downloads.
pub const KETTEN_ZUSTAND: [(&str, &str); 2] = [
    (HARNESS_OPENCODE, ".opencode-sitzung/cache"),
    (HARNESS_OPENCODE, ".opencode-sitzung/cache/opencode"),
];

/// The places of [`KETTEN_ZUSTAND`] of `harness`, relative to the home, each after its parent.
pub fn ketten_zustand(harness: &str) -> impl Iterator<Item = &'static str> + '_ {
    KETTEN_ZUSTAND
        .iter()
        .filter(move |(h, _)| *h == harness)
        .map(|(_, ort)| *ort)
}

/// The configuration files of a harness that "Lauf starten" writes outside and that the enclosure binds read-only, as
/// (harness, place below the home). The agent cannot change its own provider and MCP configuration. No other place
/// and no other harness is allowed. `pi` has two: its provider file and its MCP file with the search tool of the session;
/// bound read-only, `pi mcp add` of the agent cannot change or replace the server (a mount point can be neither written
/// nor removed nor renamed). Its third is its settings file ([`PI_EINSTELLUNGEN_ZIEL`]), so neither the agent nor a reload
/// gives the tool `bash` a prefix or a shell of its own. Its fourth is its file of keys ([`PI_SCHLUESSEL_ZIEL`]), so no
/// key of the agent runs as a command at the next start.
pub const DATEI_ZIELE: [(&str, &str); 11] = [
    ("pi", ".pi/agent/models.json"),
    ("pi", ".pi/agent/mcp.json"),
    ("pi", PI_EINSTELLUNGEN_ZIEL),
    ("pi", PI_SCHLUESSEL_ZIEL),
    ("copilot", ".copilot/wb-mcp.json"),
    ("copilot", COPILOT_MCP_KONFIG_ZIEL),
    ("copilot", COPILOT_LSP_KONFIG_ZIEL),
    ("copilot", COPILOT_EINSTELLUNGEN_ZIEL),
    (
        "opencode",
        ".opencode-sitzung/config/opencode/opencode.json",
    ),
    (HARNESS_CLAUDE, CLAUDE_MCP_ZIEL),
    (HARNESS_CLAUDE, CLAUDE_EINSTELLUNGEN_ZIEL),
];

/// The fixed stand-in for the token of the cloud harness: `gho_` and 36 zeros (contract 1 of the cloud route). The
/// real key never enters the enclosure; the relay outside swaps this text for it.
///
/// The text is put together from parts so that no tool that looks for token shapes in source files takes it for a key.
pub const COPILOT_PLATZHALTER: &str =
    concat!("gho_", "000000000000", "000000000000", "000000000000");

/// The state folder of the session: always empty at the start, mounted below the home of the session; it is never the
/// state of the operator. Only the place of the conversation inside it ([`GESPRAECH_ORTE`]) may carry what an earlier
/// session wrote: the settings of the harness never pass from one session to the next (contract 1, Fassung 2, OPEN 34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zustand {
    /// The folder on the host: exists, belongs to the own user, and is empty.
    pub host: PathBuf,
    /// Its name below the home inside the enclosure, one plain segment (for example `.claude`).
    pub name: String,
    /// The session continues the conversation of an earlier one (contract 1, Fassung 2): the folder of the conversation
    /// holds its state and need not be empty. Only together with `gespraech`.
    pub fortsetzen: bool,
    /// The folder of the conversation on the host, if the session keeps one: it exists, belongs to the own user, is
    /// empty unless `fortsetzen` is set, and is bound writable at the place of the harness in [`GESPRAECH_ORTE`] below
    /// the state folder.
    pub gespraech: Option<PathBuf>,
}

/// The place of the conversation of each harness below its state folder (measured 27.11.2026 with claude 2.1.332,
/// copilot 1.0.116, pi 1.6.1 and opencode 1.19.5, contract 1, "Gespräch und Einstellungen im Zustandsordner"). No path
/// a harness reads as a setting lies below these places. For `opencode` it is the folder of its database, which
/// `OPENCODE_DB` of [`OPENCODE_UMGEBUNG`] names relative to the data folder.
pub const GESPRAECH_ORTE: [(&str, &str); 4] = [
    ("claude", "projects"),
    ("copilot", "session-state"),
    ("pi", "agent/sessions"),
    ("opencode", "data/opencode/gespraech"),
];

/// The place of the conversation of `harness` below its state folder, if it has one.
#[must_use]
pub fn gespraech_ort(harness: &str) -> Option<&'static str> {
    GESPRAECH_ORTE
        .iter()
        .find(|(h, _)| *h == harness)
        .map(|(_, ort)| *ort)
}

/// The environment of the harness. Nothing else reaches it: the profile clears the environment first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Umgebung {
    /// `HOME`; must be the home of the description.
    pub home: String,
    /// `PATH`.
    pub path: String,
    /// `TERM`.
    pub term: String,
    /// `LANG`.
    pub lang: String,
    /// `TMPDIR`, an absolute path (the profile mounts a private `/tmp`).
    pub tmpdir: String,
}

/// What the host contributes to the system part of the profile: the owner and the layout of `/usr`.
/// It is a value so that the profile builder stays a pure function; [`System::vom_host`] reads the real host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    /// The numeric user of the process. The profile makes `/run/user/<uid>` an empty folder.
    pub uid: u32,
    /// Links of the host root that the enclosure repeats, as (link text, link path), for example `usr/bin` and `/bin`.
    pub symlinks: Vec<(String, String)>,
    /// Read-only bindings of the system part, as (host path, path in the enclosure).
    pub ro_binds: Vec<(String, String)>,
    /// The real files of the shells of the tool cell on the host: the target of each of
    /// [`crate::zelle::ZELLE_SHELLS`] (`canonicalize`; the path itself when it is missing, any other error ends the
    /// reading of the host), and of `git` in each of
    /// [`crate::zelle::ZELLE_GIT_ORDNER`] where it exists below `/usr`, once each, sorted; the starter adds the `git` it
    /// finds through `PATH` (`profil_zelle::pfad_lesen`). The cell lies over each; only the places of
    /// [`crate::zelle::ZELLE_ZIELE`] and a `git` ([`crate::zelle::ist_git`]) are allowed.
    pub zelle_shells: Vec<String>,
}

impl System {
    /// The layout of Arch with merged `/usr`: `/bin` and `/sbin` are links to `usr/bin`, `/lib` and `/lib64` links to
    /// `usr/lib`, and five files of `/etc` are bound. A pattern for the pure tests only, never for a real enclosure:
    /// other systems link differently (Ubuntu 26.04 and Debian: `/sbin -> usr/sbin`, `/lib64 -> usr/lib64`, measured;
    /// with this pattern `bwrap` there finds no loader), so a real enclosure reads the links of the host
    /// ([`System::vom_host`]).
    #[must_use]
    pub fn usr_merge(uid: u32) -> System {
        let verweise = [
            ("usr/bin", "/bin"),
            ("usr/bin", "/sbin"),
            ("usr/lib", "/lib"),
            ("usr/lib", "/lib64"),
        ];
        System {
            uid,
            symlinks: verweise
                .iter()
                .map(|(text, pfad)| ((*text).to_owned(), (*pfad).to_owned()))
                .collect(),
            ro_binds: ETC_DATEIEN
                .iter()
                .map(|p| ((*p).to_owned(), (*p).to_owned()))
                .collect(),
            // Arch: `sh` is a link to `bash`
            zelle_shells: vec!["/usr/bin/bash".to_owned()],
        }
    }

    /// Reads the real host: the user of this process, which of `/bin`, `/sbin`, `/lib`, `/lib64`, `/lib32` are links
    /// (repeated) or folders (bound), and which of the five `/etc` files exist (bound from the resolved path).
    ///
    /// # Errors
    /// [`Fehler::NichtVerfuegbar`] on every system but Linux; [`Fehler::QuelleUnbrauchbar`] when the user of the
    /// process cannot be read.
    pub fn vom_host() -> Result<System, Fehler> {
        System::vom_host_mit(Path::new(ORDNERMARKE_PFAD))
    }

    /// As [`System::vom_host`], with the host path of the command of the human a parameter (for tests). When that
    /// file exists, the enclosure hides it: `/dev/null` is bound over [`ORDNERMARKE_PFAD`] right after the bind of
    /// `/usr` (contract 1, "Ordnermarke": the command is not there inside). Without the file there is no bind,
    /// because `bwrap` fails at a missing place in the read-only `/usr`.
    ///
    /// # Errors
    /// As [`System::vom_host`].
    pub fn vom_host_mit(ordnermarke: &Path) -> Result<System, Fehler> {
        // one body with a `cfg` block per system: cargo-mutants does not evaluate `cfg` (see `starter::selbsttest_lauf`)
        #[cfg(target_os = "linux")]
        let host = host_linux::lesen();
        #[cfg(not(target_os = "linux"))]
        let host: Result<System, Fehler> = Err(Fehler::NichtVerfuegbar);
        let mut system = host?;
        if ordnermarke.exists() {
            system
                .ro_binds
                .push(("/dev/null".to_owned(), ORDNERMARKE_PFAD.to_owned()));
        }
        Ok(system)
    }
}

/// The place of the command `werkbank-ordnermarke` in the package (contract 1, open point of the contract). The enclosure sees `/usr`, so
/// it hides this file by a bind of `/dev/null` over it; this pair is the only bind of `/dev/null` the profile accepts.
pub const ORDNERMARKE_PFAD: &str = "/usr/bin/werkbank-ordnermarke";

/// The files of `/etc` the enclosure sees. No name service, no certificates: the enclosure has no network.
pub const ETC_DATEIEN: [&str; 5] = [
    "/etc/passwd",
    "/etc/group",
    "/etc/nsswitch.conf",
    "/etc/ld.so.cache",
    "/etc/localtime",
];

#[cfg(target_os = "linux")]
mod host_linux {
    use std::fs;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    use super::{ETC_DATEIEN, System};
    use crate::fehler::Fehler;

    pub(super) fn lesen() -> Result<System, Fehler> {
        let uid = fs::metadata("/proc/self")
            .map_err(|_| Fehler::QuelleUnbrauchbar("user of the process"))?
            .uid();
        let mut symlinks = Vec::new();
        let mut ro_binds = Vec::new();
        for ziel in ["/bin", "/sbin", "/lib", "/lib64", "/lib32"] {
            let pfad = Path::new(ziel);
            if pfad.is_symlink() {
                if let Some(text) = fs::read_link(pfad)
                    .ok()
                    .and_then(|t| t.to_str().map(str::to_owned))
                {
                    symlinks.push((text, ziel.to_owned()));
                }
            } else if pfad.exists() {
                ro_binds.push((ziel.to_owned(), ziel.to_owned()));
            }
        }
        for datei in ETC_DATEIEN {
            if let Ok(echt) = fs::canonicalize(datei)
                && let Some(quelle) = echt.to_str()
            {
                ro_binds.push((quelle.to_owned(), datei.to_owned()));
            }
        }
        // a path that cannot be resolved for another reason than a missing one ends here (fail closed)
        let mut zelle_shells: Vec<String> = Vec::new();
        for s in crate::zelle::ZELLE_SHELLS {
            let echt = crate::profil_zelle::host_ziel(fs::canonicalize(s))?;
            zelle_shells.push(echt.unwrap_or_else(|| s.to_owned()));
        }
        // `git` of the system folders, only where it exists and its real file lies below `/usr` (bound at the same path):
        // the cell lies over it too; any other `git` the harness finds comes from the check of `PATH`
        for o in crate::zelle::ZELLE_GIT_ORDNER {
            if let Some(e) =
                crate::profil_zelle::host_ziel(fs::canonicalize(Path::new(o).join("git")))?
                && Path::new(&e).starts_with("/usr")
            {
                zelle_shells.push(e);
            }
        }
        zelle_shells.sort();
        zelle_shells.dedup();
        Ok(System {
            uid,
            symlinks,
            ro_binds,
            zelle_shells,
        })
    }
}

/// The distribution of the host. It decides where the system bundle of certificates stands, which the session bundle
/// replaces inside the enclosure. The host bundle itself is never changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verteilung {
    /// Ubuntu and Debian: `/etc/ssl/certs/ca-certificates.crt`.
    Ubuntu,
    /// Arch and its derivatives: `/etc/ssl/certs/ca-certificates.crt` and `/etc/ssl/cert.pem` (both are links to the
    /// extracted bundle on the host; inside they are the session file).
    Arch,
}

impl Verteilung {
    /// The places inside the enclosure where the session bundle is bound. Fixed per distribution.
    #[must_use]
    pub fn bundle_orte(self) -> &'static [&'static str] {
        match self {
            Verteilung::Ubuntu => &["/etc/ssl/certs/ca-certificates.crt"],
            Verteilung::Arch => &["/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/cert.pem"],
        }
    }

    /// Reads the distribution from the text of `/etc/os-release`: `ID` or `ID_LIKE` names `ubuntu` or `debian`, or
    /// `arch`. `None` for any other system: there the cloud route is not available until its place is measured.
    #[must_use]
    pub fn aus_os_release(text: &str) -> Option<Verteilung> {
        let mut namen: Vec<String> = Vec::new();
        for zeile in text.lines() {
            if let Some((schluessel, wert)) = zeile.split_once('=')
                && matches!(schluessel, "ID" | "ID_LIKE")
            {
                let wert = wert.trim().trim_matches('"').trim_matches('\'');
                namen.extend(wert.split_whitespace().map(str::to_ascii_lowercase));
            }
        }
        if namen.iter().any(|n| n == "ubuntu" || n == "debian") {
            Some(Verteilung::Ubuntu)
        } else if namen.iter().any(|n| n == "arch") {
            Some(Verteilung::Arch)
        } else {
            None
        }
    }

    /// The distribution of this host, from `/etc/os-release`.
    ///
    /// # Errors
    /// [`Fehler::NichtVerfuegbar`] when the file cannot be read or the distribution is not known.
    pub fn vom_host() -> Result<Verteilung, Fehler> {
        std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|t| Verteilung::aus_os_release(&t))
            .ok_or(Fehler::NichtVerfuegbar)
    }
}

/// The exit of a cloud harness ([`HARNESS_COPILOT`], [`HARNESS_CLAUDE`]): a loopback forwarder inside the enclosure, the socket of the
/// relay outside, and the bundle of certificates of the session. The crate only binds what it is given; the relay and
/// the throw-away certificate authority are made by the program "Lauf starten" outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cloud {
    /// The socket of the relay on the host. It stands at [`GAST_MODELL_SOCKET`] inside; the description must not
    /// carry a `modell_socket` as well.
    pub weiterreicher: PathBuf,
    /// The program of the forwarder on the host (the binary `einschluss-weiter`): a regular file, bound read-only at
    /// [`GAST_WEITER`]. It listens on `127.0.0.1:`[`WEITER_PORT`] inside and passes the bytes to the relay socket.
    pub weiter_programm: PathBuf,
    /// The bundle file of the session on the host (the bundle of the host plus the certificate of the session). It is
    /// bound read-only at the places of the system bundle; it lies outside every writable mount.
    pub bundle: PathBuf,
    /// The distribution, which fixes the places of the bundle.
    pub verteilung: Verteilung,
}

/// The git part of a session whose working folder is the repository of the agent (contract 1, "Eigener Git-Ordner des
/// Agenten", point 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOrdner {
    /// The object folder `<git>/objects` of the person on the host, bound read-only at the same path inside: the
    /// `objects/info/alternates` of the agent names it. `None` for a full copy, which needs nothing of the person. The git
    /// folder above it lies outside every writable place of the enclosure.
    pub objekte: Option<PathBuf>,
    /// The hook folder of the export gate (the key `ausfuhrtor.hookordner` of the installation): the value of
    /// `core.hooksPath` in the environment of the harness (contract 1, "Eigener Git-Ordner des Agenten", point 4).
    pub hookordner: PathBuf,
    /// The folder of the host for the bundle, bound writable at the same path: only in the short enclosure that "Lauf starten"
    /// starts for it (contract 1, "Eigener Git-Ordner des Agenten", point 12). `None` for the harness, which never sees it.
    pub ausgabe: Option<PathBuf>,
}

/// One configuration file of the harness: a file of the own user, mode 0600, outside every writable mount, bound
/// read-only at a fixed place of [`DATEI_ZIELE`] below the home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datei {
    /// The file on the host: a regular file (no link), owned by the user, mode exactly 0600.
    pub quelle: PathBuf,
    /// The place inside the enclosure: `<heim>/<place of DATEI_ZIELE for the harness>`.
    pub ziel: PathBuf,
}

/// The platforms of the package of the cloud harness this crate knows (contract 1, "Paket der Copilot CLI").
pub const PAKET_PLATTFORMEN: [&str; 2] = ["linux-x64", "linux-arm64"];

/// The mark the cloud harness writes last when it has extracted its package.
pub const PAKET_MARKE: &str = ".extraction-complete";

/// Where the cloud harness extracts its package below the home: `<home>/.cache/copilot/pkg/<platform>/<version>`
/// (the harness takes `$XDG_CACHE_HOME` first; the enclosure never sets it).
pub const PAKET_GAST_CACHE: &str = ".cache/copilot";

/// The extracted package of the cloud harness: a complete folder of the own user outside the enclosure, bound
/// read-only at [`paket_ziel`]. Without it the harness extracts the package into the home of the enclosure, a tmpfs of
/// 16 MiB, and fails (`ENOSPC`, measured with the CLI 1.0.88).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paket {
    /// The folder on the host: `<cache>/pkg/<platform>/<version>`, a real path without links, owned by the user, with
    /// the four paths of [`paket_pfade`].
    pub quelle: PathBuf,
    /// One of [`PAKET_PLATTFORMEN`].
    pub plattform: String,
    /// The version of the package, `<number>.<number>.<number>`.
    pub fassung: String,
}

/// `true` for a version of the form `<number>.<number>.<number>` (each 1 to 9 ASCII digits).
#[must_use]
pub fn fassung_gut(text: &str) -> bool {
    let teile: Vec<&str> = text.split('.').collect();
    teile.len() == 3
        && teile
            .iter()
            .all(|t| !t.is_empty() && t.len() <= 9 && t.bytes().all(|b| b.is_ascii_digit()))
}

/// The four paths below the folder of the package that make it complete (measured for `linux-x64`: without one of them
/// the harness extracts again). The mark comes last.
#[must_use]
pub fn paket_pfade(plattform: &str) -> [String; 4] {
    [
        "index.js".to_owned(),
        "app.js".to_owned(),
        format!("prebuilds/{plattform}/runtime.node"),
        PAKET_MARKE.to_owned(),
    ]
}

/// The place of the package inside the enclosure: `<heim>/.cache/copilot/pkg/<platform>/<version>`.
#[must_use]
pub fn paket_ziel(heim: &Path, plattform: &str, fassung: &str) -> PathBuf {
    let cache = crate::pfad::gast_pfad(heim, PAKET_GAST_CACHE);
    let pkg = crate::pfad::gast_pfad(&cache, "pkg");
    crate::pfad::gast_pfad(&crate::pfad::gast_pfad(&pkg, plattform), fassung)
}

/// Everything the enclosure needs, as typed fields. All paths are absolute and normalised (see
/// [`crate::pfad::normal`]) and are real paths without links: the profile mounts what it is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beschreibung {
    /// The harness, as its identifier stands in the harness table of contract 1. It decides which login files of the
    /// account are foreign and therefore closed.
    pub harness: String,
    /// The working folder: writable, the start directory of the harness.
    pub arbeitsordner: PathBuf,
    /// The program folders of the harness: read-only, at the same path inside the enclosure.
    pub programmordner: Vec<PathBuf>,
    /// The empty state folder of the session.
    pub zustand: Zustand,
    /// The home of the user on the host. Inside the enclosure it is a private, empty tmpfs; the other mounts below it
    /// come after it.
    pub heim: PathBuf,
    /// The socket of the search process of the session on the host (contract 4). It stands at
    /// [`GAST_SUCH_SOCKET`] inside; its folder is never mounted.
    pub such_socket: PathBuf,
    /// The socket of the model path on the host, if the session has one. It stands at [`GAST_MODELL_SOCKET`].
    pub modell_socket: Option<PathBuf>,
    /// The socket of the worker request on the host, if the session has one (only with a report to the service). It
    /// stands at [`GAST_ANFORDERN_SOCKET`]; its folder is never mounted.
    pub anfordern_socket: Option<PathBuf>,
    /// The socket of the report channel of the gate on the host, if the session has one (only with `--gate-kanal`). It
    /// stands at [`GAST_GATE_SOCKET`]; its folder is never mounted. Without it the field is missing in the text form.
    pub gate_socket: Option<PathBuf>,
    /// The socket of the MCP hub of the session on the host, if the session has one (only with `--mcp-hub`). It stands at
    /// [`GAST_MCP_SOCKET`]; no other path of the folder of the hub is mounted. Without it the field is missing in the text form.
    pub mcp_socket: Option<PathBuf>,
    /// The program of the forwarder of the local route on the host (the binary `einschluss-weiter`), only together with
    /// `modell_socket`: bound read-only at [`GAST_WEITER`], it listens on `127.0.0.1:`[`LOKAL_PORT`] inside and passes
    /// the bytes to the model socket. Without it the model socket is bound, but nothing listens on the loopback.
    pub lokal_weiter: Option<PathBuf>,
    /// The exit of the cloud harness, if the session has one. Only for [`HARNESS_COPILOT`] and [`HARNESS_CLAUDE`].
    pub cloud: Option<Cloud>,
    /// The extracted package of the cloud harness, bound read-only at [`paket_ziel`]. Only for the harness
    /// [`HARNESS_COPILOT`].
    pub paket: Option<Paket>,
    /// The configuration files of the harness, bound read-only (at most one per place of [`DATEI_ZIELE`]).
    pub dateien: Vec<Datei>,
    /// The data files of the installation, bound read-only from a descriptor (at most one per place of
    /// [`DATEN_ZIELE`]).
    pub daten: Vec<Daten>,
    /// The environment of the harness.
    pub umgebung: Umgebung,
    /// Folders that must not overlap any mount: the vault, the log folder, the folder of the start file.
    pub geschuetzt: Vec<PathBuf>,
    /// The program and its arguments, as the harness table of contract 1 builds them.
    pub argv: Vec<String>,
    /// The preloader of the shell of `pi` when the run carries the channel of the mark on [`crate::MARKE_FD`] (the
    /// pre-run of `pi` only; contract 1, addendum "Kanal der Marke"). The profile then sets [`crate::MARKE_VARIABLE`]
    /// and [`crate::VORLADER_VARIABLE`], and the starter checks that the descriptor is a pipe. `None` for every other run.
    pub marke_vorlader: Option<PathBuf>,
    /// The git part when the working folder is the repository of the agent (contract 1, "Eigener Git-Ordner des Agenten"):
    /// the profile binds the objects of the person read-only after the working folder and sets the variables of git. `None`
    /// for every run without it; the field is then missing in the text form.
    pub git: Option<GitOrdner>,
    /// The host part of the system layout.
    pub system: System,
    /// The forbidden places of the tool cell (contract 1, "Werkzeug-Zelle"; decision G9-4 (c)): the package root of every
    /// harness of the configuration, as paths inside the enclosure. Empty: no cell, the profile is the one without it,
    /// byte for byte. With the package of copilot its place is forbidden too ([`crate::profil_zelle::orte`]).
    pub zelle_verboten: Vec<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::{DATEN_JE_BESCHREIBUNG, DATEN_ZIELE, daten_je_harness_hoechstens, text_gleich};

    /// The byte comparison of the compile-time count: equal texts are equal, texts of the same length that differ in
    /// one byte (first or last) are not, nor are texts of different length.
    #[test]
    fn text_gleich_compares_every_byte() {
        assert!(text_gleich("", ""));
        assert!(text_gleich("copilot", "copilot"));
        assert!(!text_gleich("copilot", "xopilot"), "first byte differs");
        assert!(!text_gleich("copilot", "copilox"), "last byte differs");
        assert!(!text_gleich("ab", "ac"));
        assert!(!text_gleich("claude", "claude2"), "different length");
        assert!(!text_gleich("", "a"));
    }

    /// The most data files of one harness, counted at run time without the compile-time helpers: it is the value of
    /// the constant and of the helper, and it is exactly reached by one harness (no harness has more).
    #[test]
    fn the_most_data_files_of_one_harness_are_counted_exactly() {
        let zahl = |h: &str| DATEN_ZIELE.iter().filter(|(g, _)| *g == h).count();
        let hoechstens = DATEN_ZIELE.iter().map(|(h, _)| zahl(h)).max().unwrap_or(0);
        assert_eq!(daten_je_harness_hoechstens(), hoechstens);
        assert_eq!(DATEN_JE_BESCHREIBUNG, hoechstens);
        assert!(DATEN_ZIELE.iter().any(|(h, _)| zahl(h) == hoechstens));
        assert!(hoechstens >= 1);
        assert!(
            hoechstens < DATEN_ZIELE.len(),
            "more than one harness has data files"
        );
    }
}
