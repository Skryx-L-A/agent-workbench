//! The check command `werkbank-anker pruefen` (section 9.4): program, rule file and entry of the hook after R-ROOT, the
//! command in the entry with an absolute path, the program of the harness after R-ROOT.

use std::ffi::OsString;

use crate::codes::Code;
use crate::rechte::{Konten, Rechte, root_eigen};

/// What the platform measured of the hook and the harness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einrichtung {
    /// The program of the hook.
    pub hook_programm: Rechte,
    /// The rule file of the hook.
    pub regeldatei: Rechte,
    /// The entry of the hook in the policy level of the harness.
    pub hook_eintrag: Rechte,
    /// The program of the harness.
    pub harness_programm: Rechte,
    /// The command in the entry.
    pub hook_befehl: String,
}

/// The result: exit and the sorted codes of the findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// 0 without a finding, 1 with one, 64 for a wrong call.
    pub exit: u8,
    /// One code per finding, sorted, each once.
    pub codes: Vec<Code>,
}

/// True for an absolute path: `/…`, a drive `X:\…`, or a fixed folder of Windows `%…%\…`.
#[must_use]
pub fn absolut(befehl: &str) -> bool {
    befehl.starts_with('/') || befehl.get(1..3) == Some(":\\") || befehl.starts_with('%')
}

/// One run with the arguments after the program name (exactly `pruefen`).
pub fn pruefen(argumente: &[OsString], e: &Einrichtung, konten: &dyn Konten) -> Ergebnis {
    if argumente != [OsString::from("pruefen")] {
        return Ergebnis {
            exit: Code::Aufruf.programm_exit(),
            codes: vec![Code::Aufruf],
        };
    }
    let mut codes = Vec::new();
    let hook_gebunden = [&e.hook_programm, &e.regeldatei, &e.hook_eintrag]
        .iter()
        .all(|r| root_eigen(r, konten));
    if !hook_gebunden || !absolut(&e.hook_befehl) {
        codes.push(Code::HookUngebunden);
    }
    if !root_eigen(&e.harness_programm, konten) {
        codes.push(Code::HarnessUngebunden);
    }
    codes.sort_by_key(|c| c.text());
    Ergebnis {
        exit: u8::from(!codes.is_empty()),
        codes,
    }
}

#[cfg(test)]
mod tests {
    use super::absolut;

    #[test]
    fn absolute_paths() {
        assert!(absolut("/usr/lib/werkbank/werkbank-gate"));
        assert!(absolut("C:\\Programme\\gate.exe"));
        assert!(absolut("%ProgramFiles%\\gate.exe"));
        assert!(!absolut("werkbank-gate"));
        assert!(!absolut("C:gate.exe"));
        assert!(!absolut(""));
        assert!(!absolut("./gate"));
    }
}
