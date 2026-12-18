//! The setup of the gate for each harness under Linux (contract `gate`, section 8; contract 1, "Einrichtung des Gate"):
//! which files of the installation a start needs, the options of `pi` and the system configuration of `opencode`.
//!
//! "Lauf starten" sets the gate up at each start, never an agent:
//! - `copilot`: the policy of the installation as a data file at `einschluss::COPILOT_POLICY_ZIEL` (the starter binds it
//!   with mode 0644 from a descriptor; the profile of copilot runs as uid 0 inside).
//! - `pi`: `--no-extensions -e <shell of pi> [-e <recall shell>] -e builtin:mcp --no-approve` right after the program
//!   ([`Gate::pi_optionen`]). The recall shell is optional and fail-safe: it is loaded only when its file passes
//!   [`datei_gut`] and its sha256 is [`PI_RECALL_SHA256`]; otherwise pi starts without it, never not at all.
//! - `opencode`: a data file at `einschluss::OPENCODE_KONFIG_ZIEL` whose `plugin` names the shell of opencode.
//! - `claude`: managed settings whose one hook runs the gate program before every tool call (`harness::claude_verwaltet`), a
//!   data file at `einschluss::CLAUDE_VERWALTET_ZIEL`. The gate does not know the format `claude` yet, so the hook stops
//!   every tool call (fail closed).
//!
//! With the report channel of the gate (`--gate-kanal`, contract 1, "Meldekanal des Gate") `copilot` gets the policy
//! [`copilot_policy_mit_kanal`] instead of that of the installation, written into the folder of the configuration files
//! of the session; `pi`, `opencode` and `claude` stay as they are.
//!
//! A start of `copilot`, `pi` or `opencode` without the gate program or without its file, or of `claude` without the gate
//! program, ends before the hand-over with
//! `lauf.harness_fehlt` (A165: a missing required function blocks the start visibly with a fixed code).
//!
//! `pi` ends a load error of an extension with code 0 under `--list-models` and writes only a line of its own; an
//! interactive start can run on without the shell. Before every start of `pi` "Lauf starten" therefore checks the
//! sha256 of the shell ([`Gate::pi_sha256`]) and runs the pre-run ([`Gate::vorlauf_argv`]) in the same profile and
//! environment as the start: the start follows only on code 0 and exactly one line [`PI_MARKE`] on standard error
//! ([`vorlauf_gut`]); otherwise `lauf.harness_fehlt`.
//!
//! Under Linux the paths come from the optional key `gate` of the own configuration, without it they are those of the
//! installation ([`Gate::installation`]). Under Windows only `pi` gets the gate, with the options of [`pi_optionen`] and the
//! shells of its product folder (`ablauf_win::uebergabe`); there is no pre-run there.

use std::path::{Path, PathBuf};
use std::time::Duration;

use einstellungen::json::text_schreiben;

/// The gate program of the installation (contract `gate`, section 1).
pub const PROGRAMM: &str = "/usr/lib/werkbank/werkbank-gate";
/// The policy of `copilot` in the installation: the template of contract `gate`, section 10, the same file the IT may
/// copy into the policy folder of the machine. "Lauf starten" never copies it; it binds it inside the enclosure only.
pub const COPILOT_POLICY: &str = "/usr/share/werkbank/vorlage/copilot-policy-wb-gate.json";
/// The shell of `pi` in the installation (contract `gate`, section 9).
pub const PI_HUELLE: &str = "/usr/lib/werkbank/gate/pi/wb-gate.js";
/// The shell of `opencode` in the installation (contract `gate`, section 9).
pub const OPENCODE_HUELLE: &str = "/usr/lib/werkbank/gate/opencode/wb-gate.js";
/// The sha256 of the shell of `pi` in the installation, in lower-case hex: the one of its line in the positive list of
/// the package (contract `paket`; a test compares both).
pub const PI_HUELLE_SHA256: &str =
    "9c71a103dc4febb4c830685d54c51ec9f3030ca0a46f0d20d97c4cf7c08dbacf";
/// The file name of the preloader of the shell of `pi`: it stands next to the shell ([`Gate::pi_vorlader`]).
pub use einschluss::VORLADER_NAME;
/// The sha256 of the preloader of the shell of `pi` in lower-case hex: the one of its line in the positive list of the
/// package (contract `paket`; a test compares both). The pre-run starts only with a preloader of this sha256.
pub const PI_VORLADER_SHA256: &str =
    "2787d5ce6b3a0c61256dcd44119c8b8113562ddf02b9c8f5f0f3448b5a06c183";
/// The recall shell of `pi` in the installation (contract `brain-hooks`, section 4.7). It is no file of the gate: a
/// start without it goes on without recall.
pub const PI_RECALL: &str = "/usr/lib/werkbank/brain/pi/wb-recall.js";
/// The sha256 of the recall shell of `pi` in lower-case hex: the one of its line in the positive list of the package
/// (contract `paket`; a test compares both).
pub const PI_RECALL_SHA256: &str =
    "f6ad281e4ab7e320600da9047bca62bc5faefd3a728fe1d685908a38911a82ca";
/// The sha256 of the program of `opencode` under Linux in lower-case hex: `package/bin/opencode` of the npm package
/// `opencode-linux-x64` 1.19.5, the fixed version of contract `start`, section opencode (decision of the operator, 27.11.2026).
/// Before each start of `opencode` step 8 compares the program of the configuration with it (decision of the orchestrator,
/// 13.12.2026). It stands in the code and never in the configuration, so the program cannot be exchanged silently.
pub const OPENCODE_SHA256: &str =
    "7df4e4136301f16589b0f30bf91a61380fca5f8ef22dd36570f5ebe1d4ec802c";
/// The sha256 of the program of `opencode` under Windows in lower-case hex: `opencode.exe` of the npm package
/// `opencode-windows-x64` 1.19.5 (contract `start`, section opencode; decision of the orchestrator, 13.12.2026), compared like
/// [`OPENCODE_SHA256`].
pub const OPENCODE_WINDOWS_SHA256: &str =
    "d7b473388cb62555970e400ce54cdfb6d6573608beea6f8fdf382cd1a698a3fa";
/// The largest program of `opencode` that is read for its sha256; a larger file is not the program of the fixed version (both
/// are about 200 MB).
pub const OPENCODE_MAX: u64 = 512 << 20;
/// The built-in MCP support of `pi`, loaded explicitly after `--no-extensions` (contract 4, the search tool of the
/// session; the server comes from the file `.pi/agent/mcp.json` of the home).
pub const PI_MCP: &str = "builtin:mcp";
/// The option that makes `pi` ignore the project files under trust (`.pi/mcp.json`, `.pi/settings.json`, `.pi/extensions`
/// in the working folder) without asking. Without it a `.pi/mcp.json` of the working folder holds the interactive start
/// in the question of trust, and after "Trust" its server `such-mcp` replaces the one of the session (measured with
/// pi 1.7.0 and 1.8.0).
pub const PI_OHNE_VERTRAUEN: &str = "--no-approve";
/// The line the shell of `pi` writes on standard error when `pi` loads it with `--list-models` (contract `gate`,
/// section 9).
pub const PI_MARKE: &str = "wb-gate: geladen";
/// The options of the pre-run after those of the gate: no network, only the list of models.
pub const VORLAUF_OPTIONEN: [&str; 2] = ["--offline", "--list-models"];
/// The longest pre-run; then the child is ended and the start refused. Measured on the Linux test machine (contract
/// `start`, "Frist"): median 495 ms of 5 runs, the slowest (cold) 3641 ms; 30 s is about eight times that.
pub const VORLAUF_FRIST: Duration = Duration::from_secs(30);
/// The largest shell that is read for its sha256; a larger file is no shell of the installation.
pub const HUELLE_MAX: u64 = 1 << 20;

/// The files of the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    /// The gate program; the policy of copilot and both shells start it.
    pub programm: PathBuf,
    /// The policy of `copilot`.
    pub copilot_policy: PathBuf,
    /// The shell of `pi`.
    pub pi_huelle: PathBuf,
    /// The sha256 of the shell of `pi`, 64 digits of lower-case hex.
    pub pi_sha256: String,
    /// The shell of `opencode`.
    pub opencode_huelle: PathBuf,
    /// The recall shell of `pi`, `None` for none; its sha256 must be [`PI_RECALL_SHA256`].
    pub pi_recall: Option<PathBuf>,
    /// Test build only (`cfg(test)`, feature `pruefbau`): the sha256 its own small programs of `opencode` have (key
    /// `opencode_sha256` of `gate`), `None` for [`OPENCODE_SHA256`]. The delivered build has neither the field nor the key.
    #[cfg(any(test, feature = "pruefbau"))]
    pub opencode_sha256: Option<String>,
}

impl Gate {
    /// The files of the installation.
    #[must_use]
    pub fn installation() -> Gate {
        Gate {
            programm: PathBuf::from(PROGRAMM),
            copilot_policy: PathBuf::from(COPILOT_POLICY),
            pi_huelle: PathBuf::from(PI_HUELLE),
            pi_sha256: PI_HUELLE_SHA256.to_owned(),
            opencode_huelle: PathBuf::from(OPENCODE_HUELLE),
            pi_recall: Some(PathBuf::from(PI_RECALL)),
            #[cfg(any(test, feature = "pruefbau"))]
            opencode_sha256: None,
        }
    }

    /// The sha256 the program of `opencode` must have under Linux: [`OPENCODE_SHA256`]. Only the test build takes the value of
    /// the key `opencode_sha256` instead, for its own small programs; the delivered build has no other value.
    #[must_use]
    pub fn opencode_soll(&self) -> &str {
        #[cfg(any(test, feature = "pruefbau"))]
        if let Some(s) = self.opencode_sha256.as_deref() {
            return s;
        }
        OPENCODE_SHA256
    }

    /// The preloader of the shell of `pi`: [`VORLADER_NAME`] in the folder of the shell (contract 1, addendum "Kanal der
    /// Marke"). Only the pre-run loads it.
    #[must_use]
    pub fn pi_vorlader(&self) -> PathBuf {
        self.pi_huelle.with_file_name(VORLADER_NAME)
    }

    /// The argv of the pre-run of `pi`: the program, the options of the gate without the recall shell and
    /// [`VORLAUF_OPTIONEN`].
    #[must_use]
    pub fn vorlauf_argv(&self, programm: &str) -> Vec<String> {
        let mut argv = vec![programm.to_owned()];
        argv.extend(self.pi_optionen(false));
        argv.extend(VORLAUF_OPTIONEN.map(str::to_owned));
        argv
    }

    /// The file of the gate that a start of `harness` needs besides the program, `None` for a harness without
    /// one (`claude` needs the program only).
    #[must_use]
    pub fn datei(&self, harness: &str) -> Option<&Path> {
        match harness {
            "copilot" => Some(&self.copilot_policy),
            "pi" => Some(&self.pi_huelle),
            "opencode" => Some(&self.opencode_huelle),
            _ => None,
        }
    }

    /// The options of `pi` right after its program: `--no-extensions` leaves out every extension of the working folder
    /// and of the settings, `-e` loads the shell all the same, then the recall shell when `recall` is set and the
    /// configuration names one, then [`PI_MCP`] and [`PI_OHNE_VERTRAUEN`]. The order is fixed: the shell of the gate
    /// first, so its handler of `tool_call` sees every call, also those of MCP tools.
    #[must_use]
    pub fn pi_optionen(&self, recall: bool) -> Vec<String> {
        let r = self
            .pi_recall
            .as_ref()
            .filter(|_| recall)
            .map(|r| r.to_string_lossy().into_owned());
        pi_optionen(&self.pi_huelle.to_string_lossy(), r.as_deref())
    }

    /// The system configuration of `opencode` (`/etc/opencode/opencode.json` inside): only the shell as plugin.
    #[must_use]
    pub fn opencode_konfig(&self) -> String {
        let url = format!("file://{}", self.opencode_huelle.to_string_lossy());
        format!("{{\"plugin\":[{}]}}\n", text_schreiben(&url))
    }
}

/// The options of `pi` with the shell `huelle` and the recall shell `recall`, in the order of [`Gate::pi_optionen`]:
/// `--no-extensions -e <huelle> [-e <recall>] -e builtin:mcp --no-approve`. The Windows start takes the same list with the
/// paths of its product folder.
#[must_use]
pub fn pi_optionen(huelle: &str, recall: Option<&str>) -> Vec<String> {
    let mut o = vec![
        "--no-extensions".to_owned(),
        "-e".to_owned(),
        huelle.to_owned(),
    ];
    if let Some(r) = recall {
        o.push("-e".to_owned());
        o.push(r.to_owned());
    }
    o.extend(["-e", PI_MCP, PI_OHNE_VERTRAUEN].map(str::to_owned));
    o
}

/// The block `env` of each hook of the policy of `copilot` for Linux (contract `gate`, section 10, "Block `env`"): the hook
/// sets these variables itself, before `env` of `settings.json` of the agent, so `BASH_ENV`, `PATH` and `LD_*` of the agent
/// reach no program of the hook.
macro_rules! copilot_hook_env {
    () => {
        concat!(
            "\"env\": {\"BASH_ENV\": \"\", \"ENV\": \"\", \"PATH\": \"/usr/bin:/bin\", ",
            "\"LD_PRELOAD\": \"\", \"LD_LIBRARY_PATH\": \"\", \"LD_AUDIT\": \"\"}, ",
        )
    };
}

/// The text of the policy of `copilot` for Linux (contract `gate`, section 10), byte for byte the file
/// `rust/paket/ubuntu-26.04-x64/copilot-policy-wb-gate.json` (a test compares both). Only the policy with the report
/// channel is made from it ([`copilot_policy_mit_kanal`]); without the channel the start binds the file of the
/// installation. Each hook carries the block `env` (macro `copilot_hook_env`) before `exec`.
pub const COPILOT_POLICY_VORLAGE: &str = concat!(
    "{\"version\": 1,\n",
    " \"hooks\": {\n",
    "  \"sessionStart\": [{\"type\": \"command\", ",
    copilot_hook_env!(),
    "\"exec\": \"/usr/lib/werkbank/werkbank-gate\", \"args\": [\"pruefe\", ",
    "\"--format\", \"copilot\", \"--ereignis\", \"start\"], \"timeoutSec\": 30}],\n",
    "  \"preToolUse\":   [{\"type\": \"command\", ",
    copilot_hook_env!(),
    "\"exec\": \"/usr/lib/werkbank/werkbank-gate\", \"args\": [\"pruefe\", ",
    "\"--format\", \"copilot\", \"--ereignis\", \"vor\"], \"timeoutSec\": 30}],\n",
    "  \"postToolUse\":  [{\"type\": \"command\", ",
    copilot_hook_env!(),
    "\"exec\": \"/usr/lib/werkbank/werkbank-gate\", \"args\": [\"pruefe\", ",
    "\"--format\", \"copilot\", \"--ereignis\", \"nach\"], \"timeoutSec\": 30}]}}\n",
);

/// The name of the policy of `copilot` with the report channel in the folder of the configuration files of the session
/// (contract 1, "Meldekanal des Gate", point 3).
pub const COPILOT_POLICY_KANAL_NAME: &str = "gate-copilot.json";

/// The policy of `copilot` with the report channel (contract 1, "Meldekanal des Gate", point 3): [`COPILOT_POLICY_VORLAGE`]
/// byte for byte, only with `, "--melden", "/run/brain/gate.sock"` after the last member of each `args`, that is after
/// `"start"`, `"vor"` and `"nach"`.
#[must_use]
pub fn copilot_policy_mit_kanal() -> String {
    let ende = "], \"timeoutSec\"";
    let melden = format!(
        ", {}, {}{ende}",
        text_schreiben(MELDEN_OPTION),
        text_schreiben(einschluss::GAST_GATE_SOCKET)
    );
    COPILOT_POLICY_VORLAGE.replace(ende, &melden)
}

/// The option of the gate program that names the socket of the report channel (contract `gate`, section 15.3).
pub const MELDEN_OPTION: &str = "--melden";

/// Puts the options of `pi` ([`Gate::pi_optionen`] with `recall`) right after the program in `argv`; every other
/// harness keeps it.
pub fn argv_ergaenzen(argv: &mut Vec<String>, harness: &str, gate: &Gate, recall: bool) {
    if harness == "pi" {
        let nach = 1.min(argv.len());
        argv.splice(nach..nach, gate.pi_optionen(recall));
    }
}

/// The rule for a file of the gate on the result of `lstat`: a regular file (no link), owned by root or by the own user,
/// writable for no group and no other user; the program also executable for its owner.
#[must_use]
pub fn datei_gut(regulaer: bool, modus: u32, eigner: u32, eigen: u32, programm: bool) -> bool {
    regulaer
        && modus & 0o022 == 0
        && (eigner == 0 || eigner == eigen)
        && (!programm || modus & 0o100 != 0)
}

/// Whether `text` is a sha256 in the form of [`Gate::pi_sha256`]: 64 digits of lower-case hex.
#[must_use]
pub fn sha_form_gut(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The rule for the end of the pre-run: code 0 and exactly one line `<`[`PI_MARKE`]` <wert>` on standard error, with
/// the one-time value `wert` of this pre-run (contract 1, addendum "Kanal der Marke"). A line of the mark with another
/// value, or without one, does not count; a second line of the mark with the value makes the end bad.
#[must_use]
pub fn vorlauf_gut(rc: Option<i32>, fehler: &[u8], wert: &str) -> bool {
    let soll = format!("{PI_MARKE} {wert}");
    marke_wert_gut(wert)
        && rc == Some(0)
        && fehler
            .split(|b| *b == b'\n')
            .filter(|z| *z == soll.as_bytes())
            .count()
            == 1
}

/// The form of the one-time value of the mark: exactly 32 lower-case hex characters.
#[must_use]
pub fn marke_wert_gut(wert: &str) -> bool {
    wert.len() == 32 && wert.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(all(test, feature = "voll"))]
mod tests;
