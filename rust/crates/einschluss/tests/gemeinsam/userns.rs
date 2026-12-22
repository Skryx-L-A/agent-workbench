//! The prerequisite of the cases that run in a real enclosure: a user namespace the test process may make. One copy of
//! this text lives in each crate that needs it; it is a file of its own so that test programs without the shared world
//! (`tests/zelle.rs`, `tests/starter_aufruf.rs`) take it too.
#![allow(dead_code)]

use std::process::{Command, Stdio};

/// The second line of the diagnosis of a missing user namespace (fixed text, shared by every crate that probes).
const USERNS_ZEILE_2: &str = "on Ubuntu with AppArmor (kernel.apparmor_restrict_unprivileged_userns=1) load the test profile with rust/tools/userns-testprofil.sh laden (as root) or allow user namespaces for the test runner; this is not a finding of the product";

/// Runs `programm` with `args` once and answers with the fixed diagnosis when it does not end with 0. `name` is the
/// probe as the operator would type it. The reason is the first line of its standard error (at most 200 characters), or
/// the error of the start (a missing program), or its exit status.
fn userns_probe(name: &str, programm: &str, args: &[&str]) -> Result<(), String> {
    let mut c = Command::new(programm);
    c.args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let grund = match c.output() {
        Ok(aus) if aus.status.success() => return Ok(()),
        Ok(aus) => {
            let fehler = String::from_utf8_lossy(&aus.stderr).into_owned();
            let zeile = fehler.lines().map(str::trim).find(|z| !z.is_empty());
            zeile.map_or_else(|| aus.status.to_string(), str::to_owned)
        }
        Err(e) => e.to_string(),
    };
    let grund: String = grund.chars().take(200).collect();
    Err(format!(
        "userns prerequisite missing: {name} failed: {grund}\n{USERNS_ZEILE_2}"
    ))
}

/// The prerequisite of every case that runs in a real enclosure: `bwrap` makes a user namespace. It probes the way the
/// case takes (`bwrap --unshare-user --ro-bind / / true`) once per test process and ends the case with a panic and the
/// fixed diagnosis when that fails. A case that needs the namespace is never green without it and never skipped.
///
/// # Panics
/// When the probe fails (the diagnosis is the message).
pub fn userns_voraussetzung() {
    static PROBE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    let ergebnis = PROBE.get_or_init(|| {
        userns_probe(
            "bwrap --unshare-user --ro-bind / / true",
            "/usr/bin/bwrap",
            &[
                "--unshare-user",
                "--ro-bind",
                "/",
                "/",
                "--",
                "/usr/bin/true",
            ],
        )
    });
    if let Err(meldung) = ergebnis {
        panic!("{meldung}");
    }
}

/// As [`userns_voraussetzung`] for a case that calls `unshare` itself: the probe is `unshare -Ur true`.
///
/// # Panics
/// When the probe fails (the diagnosis is the message).
pub fn userns_voraussetzung_unshare() {
    static PROBE: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    let ergebnis = PROBE.get_or_init(|| {
        userns_probe(
            "unshare -Ur true",
            "/usr/bin/unshare",
            &["-Ur", "--", "/usr/bin/true"],
        )
    });
    if let Err(meldung) = ergebnis {
        panic!("{meldung}");
    }
}
