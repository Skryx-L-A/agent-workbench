//! The lines and exit codes of section 6.1: ASCII, at most 200 bytes, each with `\n`, never a value of the input. On stderr
//! a decision of `pruefe --ereignis vor` writes the log line of section 15.1.

use crate::code::Code;
use crate::eingabe::Format;
use crate::kern::{Einordnung, Entscheidung, Harness};

/// What the program writes and returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ausgang {
    /// The exit code.
    pub rc: u8,
    /// The bytes on stdout.
    pub stdout: String,
    /// The bytes on stderr.
    pub stderr: String,
    /// The exit code when the line on stdout reaches no reader: a failed write (a pipe without a reader), a closed stdout or
    /// the null device (section 6.1). 2 for a refusal in the format `copilot`, where rc 0 without a line means the default of
    /// copilot and the refusal would be lost; otherwise the same as `rc`.
    pub rc_verloren: u8,
}

/// The log line of section 15.1: seven fields, keys sorted, no space, ASCII, `\n` at the end. Every value is a fixed text
/// of this crate.
fn zeile(
    aktionsname: &str,
    ergebnis: &str,
    grund: Option<Code>,
    harness: Option<Harness>,
    werkzeug: Option<&str>,
    klasse: Option<&str>,
) -> String {
    let wert = |t: Option<&str>| t.map_or_else(|| "null".to_owned(), |t| format!("\"{t}\""));
    format!(
        "{{\"aktionsname\":\"{aktionsname}\",\"ergebnis\":\"{ergebnis}\",\"fassung\":1,\"grund\":{},\"harness\":{},\
         \"werkzeug\":{},\"werkzeugklasse\":{}}}\n",
        wert(grund.map(Code::name)),
        wert(harness.map(Harness::name)),
        wert(werkzeug),
        wert(klasse)
    )
}

/// The name of the line of `pruefe --ereignis vor`.
const VOR: &str = "gate.vor";

/// The line `gate.start` or `gate.nach` of the report channel (section 15.3, point 1): `ergebnis` `gesehen`, harness
/// `copilot` (the only format of these events), no reason, no tool, no class. `aktionsname` is a fixed text of the caller.
#[must_use]
pub fn gesehen(aktionsname: &str) -> String {
    zeile(
        aktionsname,
        "gesehen",
        None,
        Some(Harness::Copilot),
        None,
        None,
    )
}

/// The exit code, the exit code without a reader and the line on stdout of a refusal or an error with `code` in `format`.
fn antwort(format: Format, code: Code) -> (u8, u8, String) {
    let (name, grund) = (code.name(), code.grund());
    match format {
        Format::Copilot => (
            code.rc_copilot(),
            2,
            format!(
                "{{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"{name}: {grund}\"}}\n"
            ),
        ),
        Format::Wb => (
            code.rc_wb(),
            code.rc_wb(),
            format!(
                "{{\"entscheidung\":\"abgelehnt\",\"code\":\"{name}\",\"grund\":\"{grund}\"}}\n"
            ),
        ),
    }
}

impl Ausgang {
    /// rc 0, nothing on stdout and stderr: every end of `nach` and `start`.
    #[must_use]
    pub fn still() -> Ausgang {
        Ausgang {
            rc: 0,
            stdout: String::new(),
            stderr: String::new(),
            rc_verloren: 0,
        }
    }

    /// The answer to a decision of the core in `format`, with the log line about `einordnung` on stderr.
    #[must_use]
    pub fn entschieden(format: Format, einordnung: Einordnung, e: Entscheidung) -> Ausgang {
        let Einordnung {
            harness,
            werkzeug,
            klasse,
        } = einordnung;
        match e {
            Entscheidung::Erlaubt => Ausgang {
                rc: 0,
                stdout: match format {
                    Format::Copilot => String::new(),
                    Format::Wb => "{\"entscheidung\":\"erlaubt\"}\n".to_owned(),
                },
                stderr: zeile(VOR, "erlaubt", None, Some(harness), werkzeug, klasse),
                rc_verloren: 0,
            },
            Entscheidung::Abgelehnt(code) => {
                let (rc, rc_verloren, stdout) = antwort(format, code);
                Ausgang {
                    rc,
                    stdout,
                    stderr: zeile(
                        VOR,
                        "abgelehnt",
                        Some(code),
                        Some(harness),
                        werkzeug,
                        klasse,
                    ),
                    rc_verloren,
                }
            }
        }
    }

    /// An error with `code` in `format` (a code of the kind "Fehler", section 6.2), before or without a decision of the core:
    /// the log line names the harness only in the format `copilot`, no tool and no class (section 15.1).
    #[must_use]
    pub fn fehler(format: Format, code: Code) -> Ausgang {
        let (rc, rc_verloren, stdout) = antwort(format, code);
        let harness = match format {
            Format::Copilot => Some(Harness::Copilot),
            Format::Wb => None,
        };
        Ausgang {
            rc,
            stdout,
            stderr: zeile(VOR, "fehler", Some(code), harness, None, None),
            rc_verloren,
        }
    }

    /// Every invalid call: rc 64, stdout empty, one line on stderr.
    #[must_use]
    pub fn aufruf() -> Ausgang {
        Ausgang {
            rc: 64,
            stdout: String::new(),
            stderr: "wb-gate: gate.aufruf\n".to_owned(),
            rc_verloren: 64,
        }
    }

    /// A panic without a format (a call that is not `pruefe`: the check command, `--version`, an invalid call): rc 70,
    /// stdout empty, one line on stderr (section 5.1).
    #[must_use]
    pub fn intern_ohne_format() -> Ausgang {
        Ausgang {
            rc: 70,
            stdout: String::new(),
            stderr: "wb-gate: gate.intern\n".to_owned(),
            rc_verloren: 70,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LESEN: Einordnung = Einordnung {
        harness: Harness::Pi,
        werkzeug: Some("read"),
        klasse: Some("lesen"),
    };

    #[test]
    fn zeilen() {
        let still = Ausgang::still();
        assert_eq!(
            (
                still.rc,
                still.stdout.as_str(),
                still.stderr.as_str(),
                still.rc_verloren
            ),
            (0, "", "", 0)
        );
        let copilot = Ausgang::entschieden(
            Format::Copilot,
            Einordnung {
                harness: Harness::Copilot,
                werkzeug: Some("view"),
                klasse: Some("lesen"),
            },
            Entscheidung::Erlaubt,
        );
        assert_eq!(
            (
                copilot.rc,
                copilot.stdout.as_str(),
                copilot.stderr.as_str(),
                copilot.rc_verloren
            ),
            (
                0,
                "",
                "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"erlaubt\",\"fassung\":1,\"grund\":null,\"harness\":\"copilot\",\"werkzeug\":\"view\",\"werkzeugklasse\":\"lesen\"}\n",
                0
            )
        );
        let wb = Ausgang::entschieden(Format::Wb, LESEN, Entscheidung::Erlaubt);
        assert_eq!(
            (
                wb.rc,
                wb.stdout.as_str(),
                wb.stderr.as_str(),
                wb.rc_verloren
            ),
            (
                0,
                "{\"entscheidung\":\"erlaubt\"}\n",
                "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"erlaubt\",\"fassung\":1,\"grund\":null,\"harness\":\"pi\",\"werkzeug\":\"read\",\"werkzeugklasse\":\"lesen\"}\n",
                0
            )
        );
        let nein = Ausgang::entschieden(
            Format::Wb,
            Einordnung {
                harness: Harness::Opencode,
                werkzeug: None,
                klasse: None,
            },
            Entscheidung::Abgelehnt(Code::WerkzeugUnbekannt),
        );
        assert_eq!(
            (nein.rc, nein.stdout.as_str(), nein.stderr.as_str()),
            (
                1,
                "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.werkzeug_unbekannt\",\"grund\":\"Werkzeug unbekannt\"}\n",
                "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"abgelehnt\",\"fassung\":1,\"grund\":\"gate.werkzeug_unbekannt\",\"harness\":\"opencode\",\"werkzeug\":null,\"werkzeugklasse\":null}\n"
            )
        );
    }

    #[test]
    fn fehlerzeilen() {
        let copilot_fehler = Ausgang::fehler(Format::Copilot, Code::Intern);
        assert_eq!(
            (
                copilot_fehler.rc,
                copilot_fehler.stdout.as_str(),
                copilot_fehler.stderr.as_str()
            ),
            (
                2,
                "{\"permissionDecision\":\"deny\",\"permissionDecisionReason\":\"gate.intern: Interner Fehler\"}\n",
                "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":\"copilot\",\"werkzeug\":null,\"werkzeugklasse\":null}\n"
            )
        );
        let wb_fehler = Ausgang::fehler(Format::Wb, Code::Intern);
        assert_eq!(
            (
                wb_fehler.rc,
                wb_fehler.stdout.as_str(),
                wb_fehler.stderr.as_str()
            ),
            (
                70,
                "{\"entscheidung\":\"abgelehnt\",\"code\":\"gate.intern\",\"grund\":\"Interner Fehler\"}\n",
                "{\"aktionsname\":\"gate.vor\",\"ergebnis\":\"fehler\",\"fassung\":1,\"grund\":\"gate.intern\",\"harness\":null,\"werkzeug\":null,\"werkzeugklasse\":null}\n"
            )
        );
        let aufruf = Ausgang::aufruf();
        assert_eq!(
            (aufruf.rc, aufruf.stdout.as_str(), aufruf.stderr.as_str()),
            (64, "", "wb-gate: gate.aufruf\n")
        );
        let intern = Ausgang::intern_ohne_format();
        assert_eq!(
            (intern.rc, intern.stdout.as_str(), intern.stderr.as_str()),
            (70, "", "wb-gate: gate.intern\n")
        );
    }

    /// The longest possible line has 173 bytes without `\n` (section 15.1); every line stays at most 200 bytes.
    #[test]
    fn laengste_zeile() {
        let z = Ausgang::entschieden(
            Format::Copilot,
            Einordnung {
                harness: Harness::Copilot,
                werkzeug: Some("str_replace_editor"),
                klasse: Some("schreiben"),
            },
            Entscheidung::Abgelehnt(Code::PfadAusserhalb),
        );
        assert_eq!(z.stderr.len(), 174);
        assert!(z.stderr.is_ascii());
    }

    /// The exit code when the line on stdout reaches no reader: 2 for every line of the format `copilot` (a refusal would
    /// otherwise read as the default of copilot), otherwise the exit code itself (section 6.1).
    #[test]
    fn rc_ohne_leser() {
        for code in [Code::PfadAusserhalb, Code::BefehlGesperrt] {
            let c = Ausgang::entschieden(Format::Copilot, LESEN, Entscheidung::Abgelehnt(code));
            assert_eq!((c.rc, c.rc_verloren), (0, 2));
            let wb = Ausgang::entschieden(Format::Wb, LESEN, Entscheidung::Abgelehnt(code));
            assert_eq!((wb.rc, wb.rc_verloren), (1, 1));
        }
        for code in [Code::Intern, Code::Regeln] {
            assert_eq!(Ausgang::fehler(Format::Copilot, code).rc_verloren, 2);
            let wb = Ausgang::fehler(Format::Wb, code);
            assert_eq!(wb.rc_verloren, wb.rc);
        }
        for a in [
            Ausgang::still(),
            Ausgang::entschieden(Format::Wb, LESEN, Entscheidung::Erlaubt),
            Ausgang::aufruf(),
            Ausgang::intern_ohne_format(),
        ] {
            assert_eq!(a.rc_verloren, a.rc);
        }
    }
}
