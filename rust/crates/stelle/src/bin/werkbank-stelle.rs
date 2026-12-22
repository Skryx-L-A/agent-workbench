//! `werkbank-stelle --konfig <pfad>`: the decision point with its shell (contract 6, sections 13 and 14). It returns only on
//! a failure of the start: exit code 78 (configuration, settings, key, store or chain), 74 (a channel), 70 (the loop
//! ended), 64 (call), with the fixed reason on stderr. Under Windows the service `wb-stelle` without an argument (section 16.8).

use std::process::ExitCode;

#[cfg(unix)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let [_, schalter, pfad] = args.as_slice() else {
        return fehler(64, "aufruf");
    };
    if schalter == "--schein-oeffentlich" {
        return schein_oeffentlich(std::path::Path::new(pfad));
    }
    if schalter != "--konfig" {
        return fehler(64, "aufruf");
    }
    let zweiter = cfg!(feature = "pruefbau").then(|| rustix::process::geteuid().as_raw());
    let (code, grund) = stelle::huelle::laufen(std::path::Path::new(pfad), zweiter);
    fehler(code, grund)
}

/// `werkbank-stelle --schein-oeffentlich <pfad>` (contract 6, section 21): reads the seed of the slip key like the point does
/// (`schluessel_schein`: regular file of the caller, no link, mode exactly 0600, 32 bytes) and writes one line
/// `{"kid":"stelle-mcp-<16 hex>","oeffentlich":"<Base64>"}` on stdout, for the entry under `kids` in `halter.json`. The seed
/// itself never leaves the file. Exit code 0, or 78 with `schluessel_fehlt` on stderr and nothing on stdout.
#[cfg(unix)]
fn schein_oeffentlich(pfad: &std::path::Path) -> ExitCode {
    let Ok(samen) = stelle::huelle::schluessel_lesen(pfad) else {
        return fehler(78, "schluessel_fehlt");
    };
    let schluessel = stelle::Scheinschluessel::neu(samen, [0; 32]);
    #[allow(
        clippy::print_stdout,
        reason = "the one line of the command is its result"
    )]
    {
        println!(
            "{{\"kid\":\"{}\",\"oeffentlich\":\"{}\"}}",
            schluessel.kid(),
            schluessel.oeffentlich_b64()
        );
    }
    ExitCode::SUCCESS
}

/// Under Windows the service of section 16.8: hardening, call, frame, core image, start, pipes and loop (`stelle::sys::windows`).
#[cfg(windows)]
fn main() -> ExitCode {
    stelle::sys::windows::programm()
}

#[cfg(unix)]
fn fehler(code: u8, grund: &str) -> ExitCode {
    #[allow(
        clippy::print_stderr,
        reason = "the operating log of the point is stderr"
    )]
    {
        eprintln!("werkbank-stelle: {grund}");
    }
    ExitCode::from(code)
}
