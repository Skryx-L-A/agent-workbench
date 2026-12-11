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
}

/// The argv of the agent under Windows. `pi`: `[<bun>, --no-install, <cli.js>, --provider, wb-lokal, --model, <modell>, …]`,
/// the rest as `harness::argv` builds it. `opencode`: `harness::argv` with the program of the configuration. Every other
/// harness has no form under Windows yet: `None`, the start ends with 69 `lauf.harness_fehlt`. Under Windows there is no
/// session option: the conversations of the harness have no Windows form yet (decision of the track, 04.12.2026).
#[must_use]
pub fn agent_argv(a: &Agent<'_>) -> Option<Vec<String>> {
    let argv = crate::harness::argv(
        a.harness,
        a.programm,
        a.modell,
        Path::new(""),
        &[],
        a.effort,
        &[],
    );
    match a.harness {
        "pi" => {
            let mut v = vec![bun(a.kind)?];
            v.extend(BUN_OPTIONEN.map(str::to_owned));
            v.extend(argv);
            Some(v)
        }
        "opencode" => Some(argv),
        _ => None,
    }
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
}

/// The base address of the model path of the session for the harness: `http://127.0.0.1:<port>/v1`.
#[must_use]
pub fn basis(port: u16) -> String {
    format!("http://127.0.0.1:{port}/v1")
}

/// The environment of the agent (contract windows-einschluss, "Umgebung des Agenten" and "Vorprobe V1", point 4): empty but for
/// this list. `harness` adds its own variables: `pi` the folder of its provider file `pi_ordner` and `PI_OFFLINE`, `opencode`
/// its configuration as text with the ticket as the key of its route and the search tool `such` ([`such_befehl`]) as its only
/// MCP server, and `OPENCODE_DISABLE_PROJECT_CONFIG=1`, so no file of the working folder names a server of its own. Then the
/// ticket of the run `schein` in the variables of the harness (`crate::schein::harness_umgebung`, contract `modellweg`,
/// 17a.3). No other variable with access data; `SSH_AUTH_SOCK` never. `None` for a harness without a form, a container folder
/// without a drive, `pi` without `pi_ordner`, `opencode` without `such`, or a ticket out of form.
// eight inputs: each harness takes its own part of them, and the function stays pure, so that no read of a file happens here
#[allow(clippy::too_many_arguments)]
#[must_use]
pub fn umgebung(
    harness: &str,
    orte: &Orte<'_>,
    port: u16,
    modell: &str,
    effort: Option<&str>,
    pi_ordner: Option<&str>,
    such: Option<&[String]>,
    schein: &str,
) -> Option<Vec<(String, String)>> {
    let (laufwerk, pfad) = orte.container.split_at_checked(2)?;
    if !laufwerk.ends_with(':') || !pfad.starts_with('\\') {
        return None;
    }
    let mut path: Vec<String> = orte.programmordner.to_vec();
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
    ]
    .map(|(n, w)| (n.to_owned(), w))
    .to_vec();
    match harness {
        "pi" => {
            v.push(("PI_CODING_AGENT_DIR".to_owned(), pi_ordner?.to_owned()));
            v.push(("PI_OFFLINE".to_owned(), "1".to_owned()));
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
        _ => return None,
    }
    // a harness without a ticket in its variables (copilot with an account) has no form under Windows yet
    v.extend(crate::schein::harness_umgebung(harness, false, schein)?);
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

/// The start of the starter: the calls of the system step 8 needs.
pub trait StarterSystem {
    /// The started process of the starter.
    type Starter;

    /// Starts `argv[0]` with the arguments `argv[1..]` in the folder `ordner` and an environment that is empty but for
    /// `umgebung`; the agent gets both from the starter (contract `dienst`, section 21a point 5, "Ablauf"). Standard input,
    /// output and error are those of this program: the agent talks to the person in the same terminal. `None` for every
    /// error and for an empty `argv`.
    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
    ) -> Option<Self::Starter>;

    /// Waits for the end of the starter and gives its exit code. `None` when there is none.
    fn starter_warten(&self, starter: Self::Starter) -> Option<i32>;
}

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
pub fn uebergeben<S, K>(
    sys: &S,
    argv: &[String],
    ordner: &Path,
    umgebung: &[(String, String)],
    klient: Option<K>,
) -> Ende
where
    S: StarterSystem,
    K: super::Meldeweg,
{
    let Some(starter) = sys.starter_starten(argv, ordner, umgebung) else {
        let f = crate::fehler::Fehler::HarnessFehlt;
        if let Some(mut k) = klient {
            k.schreiben(crate::meldezeile::zeile(&f).as_bytes());
        }
        return Ende::Fehler(f);
    };
    if let Some(mut k) = klient {
        k.schreiben(LAEUFT);
    }
    match sys.starter_warten(starter) {
        Some(code) => Ende::Agent(code),
        None => Ende::Fehler(crate::fehler::Fehler::Intern),
    }
}

#[cfg(test)]
mod tests;
