//! The check command `pruefen --harness copilot --ordner <pfad> [--melden <ort>]` (section 7, A66, A165).
//!
//! It reads every file `*.json` of a folder of copilot hook files, looks for the three hooks of `wb-gate` and starts the
//! hook of preToolUse twice with fixed probes. Its lines never name a path or a value of a file. With `--melden <ort>` a hook
//! counts only when its `args` end with the pair `--melden <ort>`, and the probes run without that pair, so they never send.

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::ausgabe::Ausgang;
use crate::json;
use crate::pfad::{self, Form};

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
        return Ausgang {
            rc: 66,
            stdout: String::new(),
            stderr: "wb-gate: gate.ordner\n".to_owned(),
            rc_verloren: 66,
        };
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
        if art == "vor" && !wirkt(eintrag, ordner, melden.is_some()) {
            zeilen.push(format!("gate.hook_wirkt_nicht: {ereignis}"));
        }
    }
    if zeilen.is_empty() {
        return Ausgang {
            rc: 0,
            stdout: "vollstaendig: sessionStart, preToolUse, postToolUse\n".to_owned(),
            stderr: String::new(),
            rc_verloren: 0,
        };
    }
    Ausgang {
        rc: 1,
        stdout: format!("{}\n", zeilen.join("\n")),
        stderr: String::new(),
        rc_verloren: 1,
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
fn wirkt(eintrag: &Value, ordner: &Path, ohne_paar: bool) -> bool {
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
    matches!(probe(exec, &args, &lesen), Some((0, aus)) if aus.is_empty())
        && matches!(probe(exec, &args, &schreiben), Some((0, aus)) if verweigert(&aus))
}

/// The path of the probe `create`: outside of `cwd`, in the form of `cwd`.
fn ausserhalb(cwd: &str) -> &'static str {
    match pfad::absolut(cwd) {
        Some(Form::Windows) => "C:\\Windows\\wb-gate-probe",
        _ => "/etc/wb-gate-probe",
    }
}

/// Exactly one line, and it holds `"permissionDecision":"deny"`.
fn verweigert(aus: &[u8]) -> bool {
    let Some(zeile) = aus.strip_suffix(b"\n") else {
        return false;
    };
    !zeile.contains(&b'\n') && zeile.windows(DENY.len()).any(|w| w == DENY)
}

/// Starts `exec` with `args`, writes `eingabe` to its stdin and waits at most [`PROBE_FRIST`]. `None` when it does not
/// start, does not end in time, ends by a signal or its stdout cannot be read; otherwise its exit code and stdout.
fn probe(exec: &str, args: &[&str], eingabe: &Value) -> Option<(i32, Vec<u8>)> {
    let ende = Instant::now() + PROBE_FRIST;
    let mut kind = Command::new(exec)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let ergebnis = lauschen(&mut kind, eingabe.to_string().into_bytes(), ende);
    if ergebnis.is_none() {
        let _ = kind.kill();
        let _ = kind.wait();
    }
    ergebnis
}

fn lauschen(kind: &mut Child, eingabe: Vec<u8>, ende: Instant) -> Option<(i32, Vec<u8>)> {
    let (mut ein, aus) = (kind.stdin.take()?, kind.stdout.take()?);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = ein.write_all(&eingabe);
        drop(ein);
        let mut text = Vec::new();
        let gelesen = aus.take(AUSGABE_GRENZE).read_to_end(&mut text);
        let _ = tx.send(gelesen.map(|_| text));
    });
    let text = rx.recv_timeout(frist::rest(ende)?).ok()?.ok()?;
    let status = warten(kind, ende)?;
    Some((status.code()?, text))
}

/// Waits for the end of `kind` until `ende`.
fn warten(kind: &mut Child, ende: Instant) -> Option<ExitStatus> {
    loop {
        if let Some(status) = kind.try_wait().ok()? {
            return Some(status);
        }
        thread::sleep(frist::rest(ende)?.min(SCHRITT));
    }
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
}
