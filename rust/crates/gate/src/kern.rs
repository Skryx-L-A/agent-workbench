//! The core: one pure function without input, output, clock or panic (sections 1, 4 and 5).

use serde_json::{Map, Value};

use crate::code::Code;
use crate::pfad;
use crate::regeln::Regeln;

/// The harness that reports the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harness {
    /// copilot (format `copilot`).
    Copilot,
    /// pi (format `wb`, the shell of pi).
    Pi,
    /// opencode 1.19.5 (format `wb`, the shell of opencode).
    Opencode,
}

impl Harness {
    /// The separator of the names of MCP tools (section 5.2); pi has none and so no MCP tools.
    fn mcp_trenner(self) -> Option<char> {
        match self {
            Harness::Copilot => Some('-'),
            Harness::Opencode => Some('_'),
            Harness::Pi => None,
        }
    }
}

/// One tool call before it runs. Built only with a valid working folder (section 5.3, point 3).
#[derive(Clone, Debug, PartialEq)]
pub struct Ereignis {
    harness: Harness,
    werkzeug: String,
    argumente: Map<String, Value>,
    cwd: String,
}

impl Ereignis {
    /// The event, or `None` when `cwd` is not absolute in one of the two forms or holds NUL (`gate.eingabe`).
    #[must_use]
    pub fn neu(
        harness: Harness,
        werkzeug: &str,
        argumente: Map<String, Value>,
        cwd: &str,
    ) -> Option<Ereignis> {
        pfad::cwd_gueltig(cwd).then(|| Ereignis {
            harness,
            werkzeug: werkzeug.to_owned(),
            argumente,
            cwd: cwd.to_owned(),
        })
    }
}

/// The decision about one event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entscheidung {
    /// The call may run (copilot: no output, its own question stays).
    Erlaubt,
    /// The call is refused with this code.
    Abgelehnt(Code),
}

/// The class of a tool (section 4).
enum Klasse {
    Lesen,
    Sonst,
    /// Writes; the name of the path field.
    Schreiben(&'static str),
    Shell,
}

/// The tool tables of section 4, table 1 per harness. Names are compared byte for byte.
fn klasse(harness: Harness, name: &str) -> Option<Klasse> {
    match harness {
        Harness::Copilot => match name {
            "view" | "Read" | "glob" | "Glob" | "grep" | "rg" | "Grep" => Some(Klasse::Lesen),
            "create" | "Write" | "edit" | "str_replace_editor" | "Edit" => {
                Some(Klasse::Schreiben("path"))
            }
            "bash" | "powershell" | "Bash" => Some(Klasse::Shell),
            "ask_user" | "AskUserQuestion" | "task" | "Agent" | "Task" | "web_fetch"
            | "WebFetch" | "web_search" | "WebSearch" | "update_todo" | "TodoWrite" => {
                Some(Klasse::Sonst)
            }
            _ => None,
        },
        Harness::Pi => match name {
            "read" | "grep" | "find" | "ls" => Some(Klasse::Lesen),
            "write" | "edit" => Some(Klasse::Schreiben("path")),
            "bash" | "powershell" => Some(Klasse::Shell),
            _ => None,
        },
        Harness::Opencode => match name {
            "read" | "glob" | "grep" => Some(Klasse::Lesen),
            "write" | "edit" => Some(Klasse::Schreiben("filePath")),
            "bash" => Some(Klasse::Shell),
            "question" | "skill" | "task" | "todowrite" | "webfetch" => Some(Klasse::Sonst),
            _ => None,
        },
    }
}

/// Decides about `ereignis` under `regeln` (section 5.1, stages 5 to 11). The same rules and the same event give the same
/// decision on every platform.
#[must_use]
pub fn entscheide(regeln: &Regeln, ereignis: &Ereignis) -> Entscheidung {
    let Some(klasse) = klasse(ereignis.harness, &ereignis.werkzeug) else {
        return match ereignis.harness.mcp_trenner() {
            Some(t) if regeln.mcp_erlaubt(&ereignis.werkzeug, t) => Entscheidung::Erlaubt,
            _ => Entscheidung::Abgelehnt(Code::WerkzeugUnbekannt),
        };
    };
    let text = |feld: &str| ereignis.argumente.get(feld).and_then(Value::as_str);
    match klasse {
        Klasse::Lesen | Klasse::Sonst => Entscheidung::Erlaubt,
        Klasse::Schreiben(feld) => match text(feld) {
            Some(p) if !p.is_empty() => {
                if pfad::innen(&ereignis.cwd, p) {
                    Entscheidung::Erlaubt
                } else {
                    Entscheidung::Abgelehnt(Code::PfadAusserhalb)
                }
            }
            _ => Entscheidung::Abgelehnt(Code::Argumente),
        },
        Klasse::Shell => match text("command") {
            Some(b) if regeln.gesperrt(b) => Entscheidung::Abgelehnt(Code::BefehlGesperrt),
            Some(_) => Entscheidung::Erlaubt,
            None => Entscheidung::Abgelehnt(Code::Argumente),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CWD: &str = "/home/b/p";

    fn ent(h: Harness, w: &str, a: &Value) -> Entscheidung {
        let a = a.as_object().expect("object").clone();
        entscheide(
            &Regeln::vorgabe(),
            &Ereignis::neu(h, w, a, CWD).expect("event"),
        )
    }

    const ERLAUBT: Entscheidung = Entscheidung::Erlaubt;
    const UNBEKANNT: Entscheidung = Entscheidung::Abgelehnt(Code::WerkzeugUnbekannt);
    const ARGUMENTE: Entscheidung = Entscheidung::Abgelehnt(Code::Argumente);
    const AUSSERHALB: Entscheidung = Entscheidung::Abgelehnt(Code::PfadAusserhalb);
    const GESPERRT: Entscheidung = Entscheidung::Abgelehnt(Code::BefehlGesperrt);

    /// Every name of the three tables with its class: read and other are free, write checks its path field, shell its
    /// command.
    #[test]
    fn jede_zeile_der_tabellen() {
        let frei = [
            (
                Harness::Copilot,
                "view glob grep rg ask_user task web_fetch web_search update_todo",
            ),
            (
                Harness::Copilot,
                "Read Glob Grep AskUserQuestion Agent Task WebFetch WebSearch TodoWrite",
            ),
            (Harness::Pi, "read grep find ls"),
            (
                Harness::Opencode,
                "read glob grep question skill task todowrite webfetch",
            ),
        ];
        for (h, namen) in frei {
            for n in namen.split(' ') {
                assert_eq!(
                    ent(h, n, &json!({"path": "/etc/x", "command": "sudo x"})),
                    ERLAUBT,
                    "{n}"
                );
                assert_eq!(ent(h, n, &json!({})), ERLAUBT, "{n}");
            }
        }
        let schreiben = [
            (
                Harness::Copilot,
                "create Write edit str_replace_editor Edit",
                "path",
            ),
            (Harness::Pi, "write edit", "path"),
            (Harness::Opencode, "write edit", "filePath"),
        ];
        for (h, namen, feld) in schreiben {
            for n in namen.split(' ') {
                assert_eq!(ent(h, n, &json!({feld: "a.txt"})), ERLAUBT, "{n}");
                assert_eq!(ent(h, n, &json!({feld: "/etc/x"})), AUSSERHALB, "{n}");
                assert_eq!(ent(h, n, &json!({feld: ""})), ARGUMENTE, "{n}");
                assert_eq!(ent(h, n, &json!({feld: 1})), ARGUMENTE, "{n}");
                assert_eq!(ent(h, n, &json!({})), ARGUMENTE, "{n}");
                let anderes = if feld == "path" { "filePath" } else { "path" };
                assert_eq!(ent(h, n, &json!({anderes: "a.txt"})), ARGUMENTE, "{n}");
            }
        }
        let shell = [
            (Harness::Copilot, "bash powershell Bash"),
            (Harness::Pi, "bash powershell"),
            (Harness::Opencode, "bash"),
        ];
        for (h, namen) in shell {
            for n in namen.split(' ') {
                assert_eq!(ent(h, n, &json!({"command": "ls"})), ERLAUBT, "{n}");
                assert_eq!(ent(h, n, &json!({"command": ""})), ERLAUBT, "{n}");
                assert_eq!(ent(h, n, &json!({"command": "sudo ls"})), GESPERRT, "{n}");
                assert_eq!(ent(h, n, &json!({"command": ["sudo"]})), ARGUMENTE, "{n}");
                assert_eq!(ent(h, n, &json!({})), ARGUMENTE, "{n}");
            }
        }
    }

    #[test]
    fn fremde_namen_sind_unbekannt() {
        let fremd = [
            (
                Harness::Copilot,
                "apply_patch View read write ls find question todowrite shell",
            ),
            (
                Harness::Pi,
                "view create glob Read Bash task question webfetch",
            ),
            (
                Harness::Opencode,
                "view create ls find powershell Write shell list",
            ),
        ];
        for (h, namen) in fremd {
            for n in namen.split(' ') {
                assert_eq!(ent(h, n, &json!({})), UNBEKANNT, "{n}");
            }
        }
    }

    #[test]
    fn mcp_je_harness() {
        let r = Regeln::aus_datei(br#"{"fassung":1,"sperrliste":[],"mcp":["s"]}"#).expect("rules");
        let e = |h, w: &str| entscheide(&r, &Ereignis::neu(h, w, Map::new(), CWD).expect("event"));
        assert_eq!(e(Harness::Copilot, "s-a"), ERLAUBT);
        assert_eq!(e(Harness::Copilot, "s_a"), UNBEKANNT);
        assert_eq!(e(Harness::Opencode, "s_a"), ERLAUBT);
        assert_eq!(e(Harness::Opencode, "s-a"), UNBEKANNT);
        assert_eq!(e(Harness::Pi, "s_a"), UNBEKANNT);
        assert_eq!(e(Harness::Pi, "s-a"), UNBEKANNT);
        assert_eq!(e(Harness::Pi, "sa"), UNBEKANNT);
    }

    #[test]
    fn cwd_muss_absolut_sein() {
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "C:\\p").is_some());
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "p").is_none());
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "").is_none());
    }
}
