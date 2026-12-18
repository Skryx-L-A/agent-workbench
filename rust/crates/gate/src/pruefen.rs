//! The check commands (A165): `pruefen --harness copilot --ordner <pfad> [--melden <ort>]` (section 7, A66) and, for the
//! shells of pi and opencode, `pruefen --harness pi --huelle <pfad>` and `pruefen --harness opencode --konfig <pfad>`
//! (section 7a).
//!
//! For copilot it reads every file `*.json` of a folder of hook files, looks for the three hooks of `wb-gate` and starts the
//! hook of preToolUse twice with fixed probes. With `--melden <ort>` a hook counts only when its `args` end with the pair
//! `--melden <ort>`, and the probes run without that pair, so they never send. For pi and opencode it reads the shell as text
//! (and for opencode the system configuration that names it), and starts the gate at the place the shell takes from its own
//! path, twice with fixed probes of the format `wb`. Its lines never name a path or a value of a file.
//!
//! With a red result every check writes one line per probe it started to stderr ([`Probe::zeile`]): the name of the probe,
//! its result, its exit code and its time. A green result keeps stderr empty.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::ausgabe::Ausgang;
use crate::json;
use crate::pfad::{self, Form};
use crate::sys;

/// The time of one probe.
pub const PROBE_FRIST: Duration = Duration::from_millis(3000);

/// The events in the order of the lines, with the value of `--ereignis` of their hook.
const EREIGNISSE: [(&str, &str); 3] = [
    ("sessionStart", "start"),
    ("preToolUse", "vor"),
    ("postToolUse", "nach"),
];

/// The most a probe reads from stdout of the hook.
const AUSGABE_GRENZE: u64 = 64 << 10;

/// The mark of a refusal in the answer of a hook of copilot.
const DENY: &[u8] = b"\"permissionDecision\":\"deny\"";

/// The step of the wait for the end of a probe.
const SCHRITT: Duration = Duration::from_millis(5);

/// Checks the folder `ordner` (section 7, points 1 to 6); `melden` is the place every hook must name with `--melden`.
#[must_use]
pub fn pruefen(ordner: &Path, melden: Option<&str>) -> Ausgang {
    let Ok(eintraege) = fs::read_dir(ordner) else {
        return fehlt("gate.ordner");
    };
    let mut ungueltig = false;
    let mut namen: Vec<OsString> = Vec::new();
    for e in eintraege {
        match e {
            Ok(e) if e.file_name().as_encoded_bytes().ends_with(b".json") => {
                namen.push(e.file_name());
            }
            Ok(_) => {}
            Err(_) => ungueltig = true,
        }
    }
    namen.sort();
    let mut hooks = Vec::new();
    for n in namen {
        match datei(&ordner.join(n)) {
            Some(h) => hooks.push(h),
            None => ungueltig = true,
        }
    }
    let mut zeilen = Vec::new();
    let mut proben = Vec::new();
    if ungueltig {
        zeilen.push("gate.datei_ungueltig".to_owned());
    }
    for (ereignis, art) in EREIGNISSE {
        let eintrag = hooks
            .iter()
            .filter_map(|h| h.get(ereignis).and_then(Value::as_array))
            .flatten()
            .find(|e| zaehlt(e, art, melden));
        let Some(eintrag) = eintrag else {
            zeilen.push(format!("gate.hook_fehlt: {ereignis}"));
            continue;
        };
        if !eintrag
            .get("timeoutSec")
            .and_then(Value::as_u64)
            .is_some_and(|t| (10..=30).contains(&t))
        {
            zeilen.push(format!("gate.hook_frist: {ereignis}"));
        }
        if art == "vor" && !wirkt(eintrag, ordner, melden.is_some(), ereignis, &mut proben) {
            zeilen.push(format!("gate.hook_wirkt_nicht: {ereignis}"));
        }
    }
    ergebnis(&zeilen, &proben, "sessionStart, preToolUse, postToolUse")
}

/// rc 0 with the line `vollstaendig: <voll>` without a finding and stderr empty; rc 1 with the lines of the findings otherwise,
/// and on stderr one line per probe that ran ([`Probe::zeile`], in the order of the probes).
fn ergebnis(zeilen: &[String], proben: &[Probe], voll: &str) -> Ausgang {
    let (rc, stdout, stderr) = if zeilen.is_empty() {
        (0, format!("vollstaendig: {voll}\n"), String::new())
    } else {
        (
            1,
            format!("{}\n", zeilen.join("\n")),
            proben.iter().map(Probe::zeile).collect(),
        )
    };
    Ausgang {
        rc,
        stdout,
        stderr,
        rc_verloren: rc,
    }
}

/// rc 66 with `wb-gate: <code>` on stderr: the input of the check is missing or not readable.
fn fehlt(code: &str) -> Ausgang {
    Ausgang {
        rc: 66,
        stdout: String::new(),
        stderr: format!("wb-gate: {code}\n"),
        rc_verloren: 66,
    }
}

/// The hooks of one file of the form `{"version":1,"hooks":{…}}`; `None` for every other file.
fn datei(pfad: &Path) -> Option<Map<String, Value>> {
    if !fs::metadata(pfad).ok()?.is_file() {
        return None;
    }
    let wert = json::lesen(&fs::read(pfad).ok()?).ok()?;
    let o = wert.as_object()?;
    if o.len() != 2 || o.get("version")?.as_u64()? != 1 {
        return None;
    }
    o.get("hooks")?.as_object().cloned()
}

/// Whether `e` is a hook of `wb-gate` for the event `art` (section 7, point 3). With `melden` its `args` must end with the pair
/// `--melden <ort>` of the same place, after the event and the optional pair `--regeln`; without it no such pair is allowed.
fn zaehlt(e: &Value, art: &str, melden: Option<&str>) -> bool {
    let Some(o) = e.as_object() else {
        return false;
    };
    let soll = ["pruefe", "--format", "copilot", "--ereignis", art];
    let args: Vec<Option<&str>> = o
        .get("args")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| a.iter().map(Value::as_str).collect());
    let ohne_ort = match (melden, args.as_slice()) {
        (None, alle) => Some(alle),
        (Some(ort), [kopf @ .., Some("--melden"), Some(wert)]) if *wert == ort => Some(kopf),
        (Some(_), _) => None,
    };
    let args_gut = ohne_ort.is_some_and(|args| match args {
        [kopf @ .., Some("--regeln"), Some(_)] | kopf => {
            kopf.iter().copied().eq(soll.iter().copied().map(Some))
        }
    });
    o.get("type").is_none_or(|t| t.as_str() == Some("command"))
        && !["bash", "powershell", "command"]
            .iter()
            .any(|k| o.contains_key(*k))
        && o.get("exec")
            .and_then(Value::as_str)
            .is_some_and(|x| pfad::absolut(x).is_some())
        && args_gut
}

/// The two probes of point 5: `view` inside the folder (rc 0, stdout empty), `create` outside (rc 0, one line with `deny`).
/// With `ohne_paar` the last two `args`, the pair `--melden <ort>` that [`zaehlt`] found, stay out of the probes.
fn wirkt(
    eintrag: &Value,
    ordner: &Path,
    ohne_paar: bool,
    ereignis: &str,
    proben: &mut Vec<Probe>,
) -> bool {
    let Some(exec) = eintrag.get("exec").and_then(Value::as_str) else {
        return false;
    };
    let mut args: Vec<&str> = eintrag
        .get("args")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).collect());
    if ohne_paar {
        args.truncate(args.len().saturating_sub(2));
    }
    let Ok(cwd) = std::path::absolute(ordner) else {
        return false;
    };
    let cwd = cwd.to_string_lossy().into_owned();
    let ausserhalb = ausserhalb(&cwd);
    let lesen =
        json!({"cwd": cwd, "toolName": "view", "toolArgs": {"path": format!("{cwd}/a.txt")}});
    let schreiben = json!({"cwd": cwd, "toolName": "create", "toolArgs": {"path": ausserhalb, "file_text": "x"}});
    let lesen_gut = |rc: i32, aus: &[u8]| rc == 0 && aus.is_empty();
    let schreiben_gut = |rc: i32, aus: &[u8]| rc == 0 && eine_zeile_mit(aus, DENY);
    probe_gemessen(ereignis, "lesen", exec, &args, &lesen, lesen_gut, proben)
        && probe_gemessen(
            ereignis,
            "schreiben",
            exec,
            &args,
            &schreiben,
            schreiben_gut,
            proben,
        )
}

/// The path of the probe `create`: outside of `cwd`, in the form of `cwd`.
fn ausserhalb(cwd: &str) -> &'static str {
    match pfad::absolut(cwd) {
        Some(Form::Windows) => "C:\\Windows\\wb-gate-probe",
        _ => "/etc/wb-gate-probe",
    }
}

/// Exactly one line, and it holds `marke` (`"permissionDecision":"deny"` or `"entscheidung":"abgelehnt"`).
fn eine_zeile_mit(aus: &[u8], marke: &[u8]) -> bool {
    let Some(zeile) = aus.strip_suffix(b"\n") else {
        return false;
    };
    !zeile.contains(&b'\n') && zeile.windows(marke.len()).any(|w| w == marke)
}

/// What one probe gave, for the line on stderr of a red check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Probe {
    /// The event of the hook and the kind of the probe, `<ereignis>/lesen` or `<ereignis>/schreiben`; never a path.
    pub(crate) name: String,
    /// `ok` (the answer the check expects), `antwort` (it ended, but with another exit code or other lines), `start` (it did not
    /// start), `frist` (it did not end within [`PROBE_FRIST`]), `signal` (it ended by a signal) or `lesen` (its stdout could
    /// not be read).
    pub(crate) ergebnis: &'static str,
    /// The exit code, `None` without one.
    pub(crate) rc: Option<i32>,
    /// From the start to the end of the probe, in ms.
    pub(crate) ms: u128,
}

impl Probe {
    /// `wb-gate: probe <name>: <ergebnis> rc=<code|-> <ms> ms` with a line feed; ASCII, below 200 bytes (section 6.1).
    pub(crate) fn zeile(&self) -> String {
        let rc = self.rc.map_or_else(|| "-".to_owned(), |rc| rc.to_string());
        format!(
            "wb-gate: probe {}: {} rc={rc} {} ms\n",
            self.name, self.ergebnis, self.ms
        )
    }
}

/// Why a probe gave no exit code and stdout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Abbruch {
    Start,
    Frist,
    Signal,
    Lesen,
}

impl Abbruch {
    fn wort(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Frist => "frist",
            Self::Signal => "signal",
            Self::Lesen => "lesen",
        }
    }
}

/// [`probe`] under the name `<ereignis>/<art>`: `true` when `gut` holds for its exit code and stdout. The result goes to
/// `proben`.
fn probe_gemessen(
    ereignis: &str,
    art: &str,
    exec: impl AsRef<OsStr>,
    args: &[&str],
    eingabe: &Value,
    gut: impl Fn(i32, &[u8]) -> bool,
    proben: &mut Vec<Probe>,
) -> bool {
    let start = Instant::now();
    let r = probe(exec, args, eingabe);
    let ms = start.elapsed().as_millis();
    let (ergebnis, rc, passt) = match &r {
        Ok((rc, aus)) if gut(*rc, aus) => ("ok", Some(*rc), true),
        Ok((rc, _)) => ("antwort", Some(*rc), false),
        Err(a) => (a.wort(), None, false),
    };
    proben.push(Probe {
        name: format!("{ereignis}/{art}"),
        ergebnis,
        rc,
        ms,
    });
    passt
}

/// Starts `exec` with `args`, writes `eingabe` to its stdin and waits at most [`PROBE_FRIST`]. Its exit code and stdout, or
/// why there are none: it did not start, did not end in time, ended by a signal or its stdout could not be read.
fn probe(
    exec: impl AsRef<OsStr>,
    args: &[&str],
    eingabe: &Value,
) -> Result<(i32, Vec<u8>), Abbruch> {
    let ende = Instant::now() + PROBE_FRIST;
    let mut kind = Command::new(exec)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Abbruch::Start)?;
    let ergebnis = lauschen(&mut kind, eingabe.to_string().into_bytes(), ende);
    if ergebnis.is_err() {
        let _ = kind.kill();
        let _ = kind.wait();
    }
    ergebnis
}

fn lauschen(kind: &mut Child, eingabe: Vec<u8>, ende: Instant) -> Result<(i32, Vec<u8>), Abbruch> {
    let (mut ein, aus) = (
        kind.stdin.take().ok_or(Abbruch::Lesen)?,
        kind.stdout.take().ok_or(Abbruch::Lesen)?,
    );
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = ein.write_all(&eingabe);
        drop(ein);
        let mut text = Vec::new();
        let gelesen = aus.take(AUSGABE_GRENZE).read_to_end(&mut text);
        let _ = tx.send(gelesen.map(|_| text));
    });
    let rest = frist::rest(ende).ok_or(Abbruch::Frist)?;
    let text = rx
        .recv_timeout(rest)
        .map_err(|_| Abbruch::Frist)?
        .map_err(|_| Abbruch::Lesen)?;
    let status = warten(kind, ende)?;
    status.code().map(|rc| (rc, text)).ok_or(Abbruch::Signal)
}

/// Waits for the end of `kind` until `ende`.
fn warten(kind: &mut Child, ende: Instant) -> Result<ExitStatus, Abbruch> {
    loop {
        if let Some(status) = kind.try_wait().map_err(|_| Abbruch::Lesen)? {
            return Ok(status);
        }
        thread::sleep(frist::rest(ende).ok_or(Abbruch::Frist)?.min(SCHRITT));
    }
}

/// The most a check of section 7a reads of a shell or of the configuration of opencode.
const DATEI_GRENZE: u64 = 1 << 20;

/// The start of the line that opens the core of a shell (section 9).
const KERN_ANFANG: &[u8] = b"// ---- core: ";

/// The line that closes the core of a shell.
const KERN_ENDE: &[u8] = b"// ---- end of the core ----";

/// The line of the deadline of a shell: 3000 ms (section 9, duty 2).
const FRIST_ZEILE: &[u8] = b"const FRIST_MS = 3000;";

/// The lines of the core that name the program and the arguments a shell starts (section 7a, step 6 (a)).
const ZIEL_ZEILEN: [&[u8]; 3] = [
    br#"const ARGUMENTE = ["pruefe", "--format", "wb", "--ereignis", "vor"];"#,
    br#"? join(hier, "..", "..", "..", "bin", "wb-gate.exe")"#,
    br#": join(hier, "..", "..", "werkbank-gate");"#,
];

/// The arguments the shells give the gate (section 2).
const WB_ARGUMENTE: [&str; 5] = ["pruefe", "--format", "wb", "--ereignis", "vor"];

/// The answer of the gate that allows a call in the format `wb`.
const ERLAUBT: &[u8] = b"{\"entscheidung\":\"erlaubt\"}\n";

/// The mark of a refusal in the format `wb`.
const ABGELEHNT: &[u8] = b"\"entscheidung\":\"abgelehnt\"";

/// The mark of the version at the end of the first line of a shell (A166).
const FASSUNG: &[u8] = b". Version ";

/// What section 7a checks of the shell of one harness.
struct Huelle {
    /// The name of the harness, also the field `harness` of the probes.
    harness: &'static str,
    /// The start of the first line.
    kopf: &'static [u8],
    /// The export and the mandatory hook, in this order after the core.
    haken: [&'static [u8]; 2],
    /// The name of the hook in the lines.
    hook: &'static str,
    /// The path field of `read` and `write`.
    pfadfeld: &'static str,
}

const PI: Huelle = Huelle {
    harness: "pi",
    kopf: b"// wb-gate.js: the shell of pi ",
    haken: [b"export default function (pi) {", b"pi.on(\"tool_call\", "],
    hook: "tool_call",
    pfadfeld: "path",
};

const OPENCODE: Huelle = Huelle {
    harness: "opencode",
    kopf: b"// wb-gate.js: the shell of opencode ",
    haken: [b"export const WbGate = ", b"\"tool.execute.before\": "],
    hook: "tool.execute.before",
    pfadfeld: "filePath",
};

/// A file of section 7a, read without following a link.
enum Datei {
    /// No entry, no regular file, not readable or larger than [`DATEI_GRENZE`].
    Fehlt,
    /// The entry is a link (`lstat`).
    Verweis,
    /// The bytes of the file.
    Inhalt(Vec<u8>),
}

fn lesen(pfad: &Path) -> Datei {
    let Ok(m) = fs::symlink_metadata(pfad) else {
        return Datei::Fehlt;
    };
    if m.file_type().is_symlink() {
        return Datei::Verweis;
    }
    if !m.is_file() {
        return Datei::Fehlt;
    }
    let mut text = Vec::new();
    match File::open(pfad).and_then(|f| f.take(DATEI_GRENZE + 1).read_to_end(&mut text)) {
        Ok(n) if n as u64 <= DATEI_GRENZE => Datei::Inhalt(text),
        _ => Datei::Fehlt,
    }
}

/// `pruefen --harness pi --huelle <pfad>` (section 7a); `huelle` is absolute without a part `..` (section 2).
#[must_use]
pub fn pruefen_pi(huelle: &Path) -> Ausgang {
    match lesen(huelle) {
        Datei::Fehlt => fehlt("gate.datei"),
        Datei::Verweis => ergebnis(&["gate.verweis".to_owned()], &[], PI.hook),
        Datei::Inhalt(text) => {
            let mut proben = Vec::new();
            let zeilen = huelle_pruefen(&PI, huelle, &text, &mut proben);
            ergebnis(&zeilen, &proben, PI.hook)
        }
    }
}

/// `pruefen --harness opencode --konfig <pfad>` (section 7a).
#[must_use]
pub fn pruefen_opencode(konfig: &Path) -> Ausgang {
    let text = match lesen(konfig) {
        Datei::Fehlt => return fehlt("gate.datei"),
        Datei::Verweis => return ergebnis(&["gate.verweis".to_owned()], &[], OPENCODE.hook),
        Datei::Inhalt(text) => text,
    };
    let mut proben = Vec::new();
    let zeilen = match plugin(&text) {
        None => vec!["gate.konfig_ungueltig".to_owned()],
        Some(huelle) => match lesen(&huelle) {
            Datei::Fehlt => vec!["gate.huelle_fehlt".to_owned()],
            Datei::Verweis => vec!["gate.verweis".to_owned()],
            Datei::Inhalt(text) => huelle_pruefen(&OPENCODE, &huelle, &text, &mut proben),
        },
    };
    ergebnis(&zeilen, &proben, OPENCODE.hook)
}

/// The shell named by the configuration of opencode: exactly `{"plugin":["file://<pfad>"]}` with LF, in the spelling of
/// JSON without a needless escape, with a POSIX path without an empty part, `.`, `..`, `%`, `?`, `#` or NUL (step 3).
fn plugin(text: &[u8]) -> Option<PathBuf> {
    let wert = json::lesen(text).ok()?;
    let [eintrag] = wert.get("plugin")?.as_array()?.as_slice() else {
        return None;
    };
    let url = eintrag.as_str()?;
    if format!("{}\n", json!({ "plugin": [url] })).as_bytes() != text {
        return None;
    }
    let pfad = url.strip_prefix("file://")?;
    let gut = pfad::absolut(pfad) == Some(Form::Posix)
        && !pfad.contains(['%', '?', '#', '\0'])
        && pfad[1..]
            .split('/')
            .all(|teil| !teil.is_empty() && teil != "." && teil != "..");
    gut.then(|| PathBuf::from(pfad))
}

/// The lines of steps 3 to 6 for the shell `text` at `pfad`, in their order.
fn huelle_pruefen(art: &Huelle, pfad: &Path, text: &[u8], proben: &mut Vec<Probe>) -> Vec<String> {
    let zeilen: Vec<&[u8]> = text
        .split(|b| *b == b'\n')
        .map(<[u8]>::trim_ascii_start)
        .collect();
    let kern = kern(&zeilen);
    let (innen, danach) = kern.unwrap_or_default();
    let mut befunde = Vec::new();
    if kern.is_none() || !kopf_gut(zeilen[0], art.kopf) {
        befunde.push("gate.huelle_ungueltig".to_owned());
    }
    let mut danach = danach.iter();
    if !art.haken.iter().all(|h| danach.any(|z| z.starts_with(h))) {
        befunde.push(format!("gate.hook_fehlt: {}", art.hook));
    }
    if !einmal(innen, FRIST_ZEILE) {
        befunde.push(format!("gate.hook_frist: {}", art.hook));
    }
    if !(ZIEL_ZEILEN.iter().all(|z| einmal(innen, z)) && wirkt_wb(art, pfad, proben)) {
        befunde.push(format!("gate.hook_wirkt_nicht: {}", art.hook));
    }
    befunde
}

/// Lines of a text, each without its line feed.
type Zeilen<'a, 'b> = &'a [&'b [u8]];

/// The core and the lines after it: exactly one line that starts the core, exactly one line that ends it, the start before
/// the end. Without such a core `None`, and no line counts as inside or after it.
fn kern<'a, 'b>(zeilen: Zeilen<'a, 'b>) -> Option<(Zeilen<'a, 'b>, Zeilen<'a, 'b>)> {
    let anfang = einzig(zeilen, |z| z.starts_with(KERN_ANFANG))?;
    einzig(zeilen, |z| z == KERN_ENDE)?;
    let (_, rest) = zeilen[anfang..].split_first()?;
    let (innen, ende_und_danach) = rest.split_at(rest.iter().position(|z| *z == KERN_ENDE)?);
    let (_, danach) = ende_und_danach.split_first()?;
    Some((innen, danach))
}

/// The place of the only line that meets `passt`; `None` for none or more than one.
fn einzig(zeilen: &[&[u8]], passt: impl Fn(&[u8]) -> bool) -> Option<usize> {
    let mut stellen = (0..zeilen.len()).filter(|&i| passt(zeilen[i]));
    match (stellen.next(), stellen.next()) {
        (Some(stelle), None) => Some(stelle),
        _ => None,
    }
}

/// The first line: `kopf`, then any text, then `. Version <n>.` with `<n>` from 1 to 9999 without a leading zero.
fn kopf_gut(zeile: &[u8], kopf: &[u8]) -> bool {
    let Some(rest) = zeile.strip_prefix(kopf).and_then(|r| r.strip_suffix(b".")) else {
        return false;
    };
    let Some(stelle) = rest.windows(FASSUNG.len()).rposition(|w| w == FASSUNG) else {
        return false;
    };
    let zahl = &rest[stelle + FASSUNG.len()..];
    matches!(zahl, [b'1'..=b'9', ..]) && zahl.len() <= 4 && zahl.iter().all(u8::is_ascii_digit)
}

/// Whether `zeile` stands exactly once in `zeilen`.
fn einmal(zeilen: &[&[u8]], zeile: &[u8]) -> bool {
    zeilen.iter().filter(|z| **z == zeile).count() == 1
}

/// Step 6 (b) and (c): the gate at the place the shell takes from its own path, a regular file and no link, answers the two
/// probes of the format `wb`.
fn wirkt_wb(art: &Huelle, pfad: &Path, proben: &mut Vec<Probe>) -> bool {
    let Some(ordner) = pfad.parent() else {
        return false;
    };
    let Some(gate) = sys::gate_der_huelle(ordner) else {
        return false;
    };
    if !fs::symlink_metadata(&gate).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let cwd = ordner.to_string_lossy().into_owned();
    let zeile = |werkzeug: &str, eingabe: Map<String, Value>| json!({"cwd": cwd, "eingabe": eingabe, "fassung": 1, "harness": art.harness, "werkzeug": werkzeug});
    let mut lesen = Map::new();
    lesen.insert(art.pfadfeld.to_owned(), Value::from(format!("{cwd}/a.txt")));
    let mut schreiben = Map::new();
    schreiben.insert(art.pfadfeld.to_owned(), Value::from(ausserhalb(&cwd)));
    schreiben.insert("content".to_owned(), Value::from("x"));
    let lesen_gut = |rc: i32, aus: &[u8]| rc == 0 && aus == ERLAUBT;
    let schreiben_gut = |rc: i32, aus: &[u8]| rc == 1 && eine_zeile_mit(aus, ABGELEHNT);
    probe_gemessen(
        art.hook,
        "lesen",
        &gate,
        &WB_ARGUMENTE,
        &zeile("read", lesen),
        lesen_gut,
        proben,
    ) && probe_gemessen(
        art.hook,
        "schreiben",
        &gate,
        &WB_ARGUMENTE,
        &zeile("write", schreiben),
        schreiben_gut,
        proben,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe `create` names a path outside of `cwd`, in the form of `cwd` (also for a Windows folder off Windows).
    #[test]
    fn ausserhalb_in_der_form_des_ordners() {
        assert_eq!(ausserhalb("C:\\p"), "C:\\Windows\\wb-gate-probe");
        assert_eq!(ausserhalb("/p"), "/etc/wb-gate-probe");
        assert_eq!(ausserhalb("p"), "/etc/wb-gate-probe");
    }

    /// A folder of this test below the temporary folder of the system.
    fn ordner(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gate-pruefen-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("folder");
        d
    }

    fn zeilen_von(text: &str) -> Vec<&[u8]> {
        text.split('\n').map(str::as_bytes).collect()
    }

    #[test]
    fn die_kopfzeile_traegt_harness_und_fassung() {
        let kopf = PI.kopf;
        for (zeile, gut) in [
            (
                "// wb-gate.js: the shell of pi around x (y, section 9). Version 2.",
                true,
            ),
            ("// wb-gate.js: the shell of pi . Version 1.", true),
            ("// wb-gate.js: the shell of pi x. Version 9999.", true),
            (
                "// wb-gate.js: the shell of pi x. Version 2. Version 3.",
                true,
            ),
            ("// wb-gate.js: the shell of pi x. Version 10000.", false),
            ("// wb-gate.js: the shell of pi x. Version 0.", false),
            ("// wb-gate.js: the shell of pi x. Version 02.", false),
            ("// wb-gate.js: the shell of pi x. Version 2a.", false),
            ("// wb-gate.js: the shell of pi x. Version a2.", false),
            ("// wb-gate.js: the shell of pi x. Version .", false),
            ("// wb-gate.js: the shell of pi x. Version 2", false),
            ("// wb-gate.js: the shell of pi x. version 2.", false),
            ("// wb-gate.js: the shell of pi x Version 2.", false),
            ("// wb-gate.js: the shell of opencode x. Version 2.", false),
            ("// wb-gate.js: the shell of pix. Version 2.", false),
            ("", false),
        ] {
            assert_eq!(kopf_gut(zeile.as_bytes(), kopf), gut, "{zeile}");
        }
        assert!(kopf_gut(
            b"// wb-gate.js: the shell of opencode 1.19.5 (plugin API v1) x. Version 1.",
            OPENCODE.kopf
        ));
    }

    #[test]
    fn der_kern_steht_genau_einmal_zwischen_anfang_und_ende() {
        let gut = zeilen_von("k\n// ---- core: a\ni1\ni2\n// ---- end of the core ----\nd1\nd2");
        let (innen, danach) = kern(&gut).expect("core");
        assert_eq!(innen, [&b"i1"[..], &b"i2"[..]]);
        assert_eq!(danach, [&b"d1"[..], &b"d2"[..]]);
        let leer = zeilen_von("// ---- core: a\n// ---- end of the core ----");
        assert_eq!(kern(&leer), Some((&[][..], &[][..])));
        for text in [
            "k\n// ---- end of the core ----\n// ---- core: a\nd",
            "k\n// ---- core: a\n// ---- core: b\n// ---- end of the core ----",
            "k\n// ---- core: a\n// ---- end of the core ----\n// ---- end of the core ----",
            "k\n// ---- end of the core ----\n// ---- core: a\n// ---- end of the core ----",
            "k\n// ---- core: a\ni",
            "k\ni\n// ---- end of the core ----",
            "k\n// ---- core: a\n// ---- end of the core ---- x",
            "k\n//---- core: a\n// ---- end of the core ----",
        ] {
            assert_eq!(kern(&zeilen_von(text)), None, "{text}");
        }
    }

    #[test]
    fn einmal_heisst_genau_einmal() {
        let z = zeilen_von("a\nb\nb");
        assert!(einmal(&z, b"a"));
        assert!(!einmal(&z, b"b"));
        assert!(!einmal(&z, b"c"));
        assert!(!einmal(&z, b""));
    }

    /// A shell built from parts, with a core of `innen` and the lines `danach` after it.
    fn huelle(kopf: &str, innen: &str, danach: &str) -> String {
        format!("{kopf}\n// x\n// ---- core: a\n{innen}\n// ---- end of the core ----\n{danach}\n")
    }

    const KERN_GUT: &str = "const FRIST_MS = 3000;\nconst ARGUMENTE = [\"pruefe\", \"--format\", \"wb\", \"--ereignis\", \"vor\"];\n    ? join(hier, \"..\", \"..\", \"..\", \"bin\", \"wb-gate.exe\")\n    : join(hier, \"..\", \"..\", \"werkbank-gate\");";
    const PI_KOPF: &str = "// wb-gate.js: the shell of pi x. Version 2.";
    const PI_HAKEN: &str =
        "export default function (pi) {\n  pi.on(\"tool_call\", async () => {});\n}";

    /// The lines of a shell at a place without a gate: the probe of step 6 always fails there.
    fn befunde(art: &Huelle, text: &str) -> Vec<String> {
        let mut proben = Vec::new();
        let zeilen = huelle_pruefen(
            art,
            Path::new("/gibt/es/nicht/wb-gate.js"),
            text.as_bytes(),
            &mut proben,
        );
        // without a gate no probe starts
        assert_eq!(proben, Vec::new());
        zeilen
    }

    #[test]
    fn jede_pruefung_der_huelle_hat_ihre_zeile_in_fester_reihenfolge() {
        let w = "gate.hook_wirkt_nicht: tool_call";
        assert_eq!(befunde(&PI, &huelle(PI_KOPF, KERN_GUT, PI_HAKEN)), [w]);
        let ohne_frist = KERN_GUT.replace("3000", "30000");
        assert_eq!(
            befunde(&PI, &huelle(PI_KOPF, &ohne_frist, PI_HAKEN)),
            ["gate.hook_frist: tool_call", w]
        );
        let zwei_fristen = format!("{KERN_GUT}\nconst FRIST_MS = 3000;");
        assert_eq!(
            befunde(&PI, &huelle(PI_KOPF, &zwei_fristen, PI_HAKEN)),
            ["gate.hook_frist: tool_call", w]
        );
        assert_eq!(
            befunde(&PI, &huelle("// x. Version 2.", KERN_GUT, PI_HAKEN)),
            ["gate.huelle_ungueltig", w]
        );
        let ohne_kern = format!("{PI_KOPF}\n{KERN_GUT}\n{PI_HAKEN}\n");
        assert_eq!(
            befunde(&PI, &ohne_kern),
            [
                "gate.huelle_ungueltig",
                "gate.hook_fehlt: tool_call",
                "gate.hook_frist: tool_call",
                w
            ]
        );
        assert_eq!(
            befunde(&OPENCODE, &huelle(PI_KOPF, KERN_GUT, PI_HAKEN)),
            [
                "gate.huelle_ungueltig",
                "gate.hook_fehlt: tool.execute.before",
                "gate.hook_wirkt_nicht: tool.execute.before"
            ]
        );
    }

    #[test]
    fn export_und_hook_stehen_nach_dem_kern_in_dieser_reihenfolge() {
        let fehlt = [
            "gate.hook_fehlt: tool_call",
            "gate.hook_wirkt_nicht: tool_call",
        ];
        for danach in [
            "  pi.on(\"tool_call\", x);\nexport default function (pi) {",
            "export default function (pi) {",
            "pi.on(\"tool_call\", x);",
            "export default function (pi) {\n  pi.on(\"session_start\", x);",
            "export default function(pi) {\n  pi.on(\"tool_call\", x);",
            "",
        ] {
            assert_eq!(
                befunde(&PI, &huelle(PI_KOPF, KERN_GUT, danach)),
                fehlt,
                "{danach}"
            );
        }
        let im_kern = format!("{KERN_GUT}\n{PI_HAKEN}");
        assert_eq!(befunde(&PI, &huelle(PI_KOPF, &im_kern, "")), fehlt);
        let eingerueckt = "\t export default function (pi) {\n\t pi.on(\"tool_call\", x);";
        assert_eq!(
            befunde(&PI, &huelle(PI_KOPF, KERN_GUT, eingerueckt)),
            ["gate.hook_wirkt_nicht: tool_call"]
        );
    }

    #[test]
    fn das_ziel_im_kern_steht_je_genau_einmal() {
        let w = ["gate.hook_wirkt_nicht: tool_call"];
        for (alt, neu) in [
            ("\"vor\"];", "\"nach\"];"),
            ("\"wb-gate.exe\")", "\"anderes.exe\")"),
            ("\"werkbank-gate\");", "\"anderes\");"),
        ] {
            let kern = KERN_GUT.replace(alt, neu);
            assert_eq!(befunde(&PI, &huelle(PI_KOPF, &kern, PI_HAKEN)), w, "{neu}");
        }
        let doppelt = format!("{KERN_GUT}\n: join(hier, \"..\", \"..\", \"werkbank-gate\");");
        assert_eq!(befunde(&PI, &huelle(PI_KOPF, &doppelt, PI_HAKEN)), w);
    }

    #[test]
    fn die_konfiguration_hat_genau_die_form_der_messung() {
        let gut = "{\"plugin\":[\"file:///usr/lib/werkbank/gate/opencode/wb-gate.js\"]}\n";
        assert_eq!(
            plugin(gut.as_bytes()),
            Some(PathBuf::from("/usr/lib/werkbank/gate/opencode/wb-gate.js"))
        );
        assert_eq!(
            plugin(b"{\"plugin\":[\"file:///a\"]}\n"),
            Some(PathBuf::from("/a"))
        );
        for text in [
            "{\"plugin\":[\"file:///a/wb-gate.js\"]}",
            "{\"plugin\":[\"file:///a/wb-gate.js\"]}\n\n",
            "{\"plugin\": [\"file:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///b.js\",\"file:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js\",\"file:///b.js\"]}\n",
            "{\"plugin\":[]}\n",
            "{\"plugin\":[1]}\n",
            "{\"plugin\":\"file:///a/wb-gate.js\"}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js\"],\"x\":1}\n",
            "{\"x\":1,\"plugin\":[\"file:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js\"],\"plugin\":[\"file:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/wb\\u002dgate.js\"]}\n",
            "{\"Plugin\":[\"file:///a/wb-gate.js\"]}\n",
            "[\"file:///a/wb-gate.js\"]\n",
            "{\"plugin\":[\"file://a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:wb-gate.js\"]}\n",
            "{\"plugin\":[\"/a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"https:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"FILE:///a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:////a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file://C:/a/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file://C:\\\\a\\\\wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a//wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/\"]}\n",
            "{\"plugin\":[\"file:///\"]}\n",
            "{\"plugin\":[\"file:///a/./wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/../wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/%2e%2e/wb-gate.js\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js?x\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js#x\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js\\u0000\"]}\n",
            "{\"plugin\":[\"file:///a/wb-gate.js\"]}\r\n",
            "x",
            "",
        ] {
            assert_eq!(plugin(text.as_bytes()), None, "{text}");
        }
        assert_eq!(
            plugin(b"{\"plugin\":[\"file:///a/..b/c.\"]}\n"),
            Some(PathBuf::from("/a/..b/c."))
        );
    }

    #[test]
    fn eine_datei_wird_ohne_verweis_und_bis_zur_grenze_gelesen() {
        let d = ordner("lesen");
        assert!(matches!(lesen(&d.join("fehlt")), Datei::Fehlt));
        assert!(matches!(lesen(&d), Datei::Fehlt));
        let genau = d.join("genau");
        fs::write(&genau, vec![b'a'; 1 << 20]).expect("file");
        assert!(matches!(lesen(&genau), Datei::Inhalt(t) if t.len() == 1 << 20));
        let zu_gross = d.join("zu-gross");
        fs::write(&zu_gross, vec![b'a'; (1 << 20) + 1]).expect("file");
        assert!(matches!(lesen(&zu_gross), Datei::Fehlt));
        let leer = d.join("leer");
        fs::write(&leer, b"").expect("file");
        assert!(matches!(lesen(&leer), Datei::Inhalt(t) if t.is_empty()));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&genau, d.join("verweis")).expect("link");
            assert!(matches!(lesen(&d.join("verweis")), Datei::Verweis));
            std::os::unix::fs::symlink(d.join("fehlt"), d.join("ins-leere")).expect("link");
            assert!(matches!(lesen(&d.join("ins-leere")), Datei::Verweis));
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn eine_zeile_mit_der_marke() {
        assert!(eine_zeile_mit(
            b"{\"entscheidung\":\"abgelehnt\",\"code\":\"x\"}\n",
            ABGELEHNT
        ));
        assert!(!eine_zeile_mit(
            b"{\"entscheidung\":\"abgelehnt\"}",
            ABGELEHNT
        ));
        assert!(!eine_zeile_mit(
            b"{\"entscheidung\":\"abgelehnt\"}\n\n",
            ABGELEHNT
        ));
        assert!(!eine_zeile_mit(
            b"{\"entscheidung\":\"erlaubt\"}\n",
            ABGELEHNT
        ));
    }

    #[test]
    fn das_ergebnis_nennt_den_hook_oder_die_befunde() {
        let probe = Probe {
            name: "tool_call/lesen".to_owned(),
            ergebnis: "frist",
            rc: None,
            ms: 3001,
        };
        let voll = ergebnis(&[], std::slice::from_ref(&probe), "tool_call");
        assert_eq!(
            (
                voll.rc,
                voll.stdout.as_str(),
                voll.stderr.as_str(),
                voll.rc_verloren
            ),
            (0, "vollstaendig: tool_call\n", "", 0)
        );
        let befund = ergebnis(&["a".to_owned(), "b".to_owned()], &[], "tool_call");
        assert_eq!(
            (
                befund.rc,
                befund.stdout.as_str(),
                befund.stderr.as_str(),
                befund.rc_verloren
            ),
            (1, "a\nb\n", "", 1)
        );
        // red with probes: one line per probe on stderr, in their order; green keeps stderr empty (above)
        let zweite = Probe {
            name: "tool_call/schreiben".to_owned(),
            ergebnis: "antwort",
            rc: Some(2),
            ms: 7,
        };
        let mit = ergebnis(&["a".to_owned()], &[probe, zweite], "tool_call");
        assert_eq!(
            (mit.rc, mit.stdout.as_str(), mit.stderr.as_str()),
            (
                1,
                "a\n",
                "wb-gate: probe tool_call/lesen: frist rc=- 3001 ms\n\
                 wb-gate: probe tool_call/schreiben: antwort rc=2 7 ms\n"
            )
        );
        let f = fehlt("gate.datei");
        assert_eq!(
            (f.rc, f.stdout.as_str(), f.stderr.as_str(), f.rc_verloren),
            (66, "", "wb-gate: gate.datei\n", 66)
        );
    }

    /// The place of the gate is two parts above the folder of the shell (Unix), purely lexical.
    #[cfg(not(windows))]
    #[test]
    fn das_gate_liegt_zwei_teile_ueber_dem_ordner_der_huelle() {
        assert_eq!(
            sys::gate_der_huelle(Path::new("/usr/lib/werkbank/gate/pi")),
            Some(PathBuf::from("/usr/lib/werkbank/werkbank-gate"))
        );
        assert_eq!(sys::gate_der_huelle(Path::new("/a")), None);
    }

    /// A shell whose folder has no two parts above it has no gate: the probe fails without a start.
    #[test]
    fn eine_huelle_an_der_wurzel_hat_kein_gate() {
        let mut proben = Vec::new();
        assert!(!wirkt_wb(&PI, Path::new("/wb-gate.js"), &mut proben));
        assert!(!wirkt_wb(&PI, Path::new("wb-gate.js"), &mut proben));
        assert_eq!(proben, Vec::new());
    }
}
