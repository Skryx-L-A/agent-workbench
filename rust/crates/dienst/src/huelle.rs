//! The cover of the child (`wb-dienst --exec <mit-shell|ohne-shell>[,mit-cf] <program> [arguments]`), SECURITY point of DI8.
//!
//! The carrier (`traeger::Kind`, built on `portable-pty`) starts a child with the variables of the start file and one more:
//! `portable-pty` always sets `SHELL`. The contract says the environment of the child is exactly `kind.env`, nothing else. So the
//! service starts the cover instead of the program; the cover clears the environment, puts back everything but `SHELL` (and
//! `SHELL` too, if the start file names it) and replaces itself by the program (`exec`, so the process id, the session and the
//! terminal stay the same). The cover has no `unsafe`: `CommandExt::exec` is a safe call.
//!
//! macOS: the service links Security.framework (TLS of the crate `modellwahl`) and with it CoreFoundation. CoreFoundation puts
//! [`CF_VARIABLE`] into the environment of every process that loads it, before `main`, so the cover has it too, and it keeps a valid
//! value of the own user (measured 29.11.2026 with `env -i A=1 wb-dienst --exec ohne-shell /usr/bin/env`: `A=1` and
//! `__CF_USER_TEXT_ENCODING=0x1F5:0x0:0x3`; a given `0x1F5:0x8000100:0x0` stays, a given `foo` is replaced). The cover cannot tell
//! that value from one of the start file, so the service marks the flag with [`MIT_CF`] when the start file names the variable; without
//! the mark the cover leaves it out on macOS.

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::Command;

/// The variable CoreFoundation sets in every process that loads it (macOS).
pub(crate) const CF_VARIABLE: &str = "__CF_USER_TEXT_ENCODING";

/// The mark behind the flag: the start file names [`CF_VARIABLE`], so the child keeps it.
pub(crate) const MIT_CF: &str = ",mit-cf";

/// `args` are the flag, the program and its arguments. Returns only if the program cannot be started (exit code 127).
#[must_use]
pub fn ausfuehren(args: &[String]) -> i32 {
    let [flag, programm, rest @ ..] = args else {
        return 64;
    };
    let (shell, mit_cf) = match flag.strip_suffix(MIT_CF) {
        Some(shell) => (shell, true),
        None => (flag.as_str(), false),
    };
    let mit_shell = shell == "mit-shell";
    let mut befehl = Command::new(programm);
    befehl.args(rest).env_clear();
    for (name, wert) in std::env::vars_os() {
        if name == "SHELL" && !mit_shell {
            continue;
        }
        if cfg!(target_os = "macos") && name == CF_VARIABLE && !mit_cf {
            continue;
        }
        befehl.env(name, wert);
    }
    let fehler = befehl.exec();
    let _ = writeln!(std::io::stderr(), "wb-dienst: exec: {}", fehler.kind());
    127
}

#[cfg(test)]
mod tests {
    use super::ausfuehren;

    #[test]
    fn zu_wenig_argumente() {
        assert_eq!(ausfuehren(&[]), 64);
        assert_eq!(ausfuehren(&["ohne-shell".to_owned()]), 64);
    }

    #[test]
    fn programm_fehlt() {
        assert_eq!(
            ausfuehren(&["ohne-shell".to_owned(), "/nirgends/da".to_owned()]),
            127
        );
    }
}
