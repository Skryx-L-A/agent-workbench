//! The lines and exit codes of section 6.1: ASCII, at most 200 bytes, each with `\n`, never a value of the input.

use crate::code::Code;
use crate::eingabe::Format;
use crate::kern::Entscheidung;

/// What the program writes and returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausgang {
    /// The exit code.
    pub rc: u8,
    /// The bytes on stdout.
    pub stdout: String,
    /// The bytes on stderr.
    pub stderr: String,
}

impl Ausgang {
    /// rc 0, nothing on stdout and stderr: allowed in the format `copilot`, and every end of `nach` and `start`.
    #[must_use]
    pub fn still() -> Ausgang {
        Ausgang {
            rc: 0,
            stdout: String::new(),
            stderr: String::new(),
        }
    }

    /// The answer to a decision in `format`.
    #[must_use]
    pub fn entschieden(format: Format, e: Entscheidung) -> Ausgang {
        match (format, e) {
            (Format::Copilot, Entscheidung::Erlaubt) => Ausgang::still(),
            (Format::Wb, Entscheidung::Erlaubt) => Ausgang {
                rc: 0,
                stdout: "{\"entscheidung\":\"erlaubt\"}\n".to_owned(),
                stderr: String::new(),
            },
            (_, Entscheidung::Abgelehnt(code)) => Ausgang::abgelehnt(format, code),
        }
    }

    /// A refusal or an error with `code` in `format`.
    #[must_use]
    pub fn abgelehnt(format: Format, code: Code) -> Ausgang {
        let (name, grund) = (code.name(), code.grund());
        let (rc, stdout) = match format {
            Format::Copilot => (
                code.rc_copilot(),
                format!(
                    "{{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"{name}: {grund}\"}}\n"
                ),
            ),
            Format::Wb => (
                code.rc_wb(),
                format!(
                    "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{name}\",\"grund\":\"{grund}\"}}\n"
                ),
            ),
        };
        Ausgang {
            rc,
            stdout,
            stderr: format!("wb-gate: {name}\n"),
        }
    }

    /// Every invalid call: rc 64, stdout empty, one line on stderr.
    #[must_use]
    pub fn aufruf() -> Ausgang {
        Ausgang {
            rc: 64,
            stdout: String::new(),
            stderr: "wb-gate: gate.aufruf\n".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeilen() {
        assert_eq!(
            Ausgang::entschieden(Format::Copilot, Entscheidung::Erlaubt),
            Ausgang::still()
        );
        assert_eq!(Ausgang::still().rc, 0);
        assert!(Ausgang::still().stdout.is_empty() && Ausgang::still().stderr.is_empty());
        let wb = Ausgang::entschieden(Format::Wb, Entscheidung::Erlaubt);
        assert_eq!(
            (wb.rc, wb.stdout.as_str(), wb.stderr.as_str()),
            (0, "{\"entscheidung\":\"erlaubt\"}\n", "")
        );
        let c = Ausgang::entschieden(Format::Copilot, Entscheidung::Abgelehnt(Code::Intern));
        assert_eq!(
            (c.rc, c.stdout.as_str(), c.stderr.as_str()),
            (
                2,
                "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.intern: Interner Fehler\"}\n",
                "wb-gate: gate.intern\n"
            )
        );
        let w = Ausgang::entschieden(Format::Wb, Entscheidung::Abgelehnt(Code::Intern));
        assert_eq!(
            (w.rc, w.stdout.as_str(), w.stderr.as_str()),
            (
                70,
                "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.intern\",\"grund\":\"Interner Fehler\"}\n",
                "wb-gate: gate.intern\n"
            )
        );
        let a = Ausgang::aufruf();
        assert_eq!(
            (a.rc, a.stdout.as_str(), a.stderr.as_str()),
            (64, "", "wb-gate: gate.aufruf\n")
        );
    }
}
