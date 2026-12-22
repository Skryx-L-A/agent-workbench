//! The core: one pure function without input, output, clock or panic (sections 1, 4 and 5).

use serde_json::{Map, Value};

use crate::code::Code;
use crate::pfad;
use crate::push;
use crate::regeln::{self, Regeln};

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
    /// The value of the field `harness` of the log line (section 15.1).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Harness::Copilot => "copilot",
            Harness::Pi => "pi",
            Harness::Opencode => "opencode",
        }
    }

    /// The separator of the names of MCP tools of the servers in `mcp` of the rules (section 5.2). pi has none: for pi the
    /// rules name no server, only the fixed default does.
    fn mcp_trenner(self) -> Option<char> {
        match self {
            Harness::Copilot => Some('-'),
            Harness::Opencode => Some('_'),
            Harness::Pi => None,
        }
    }

    /// The prefix of the tools of the own server [`regeln::EIGENER_SERVER`] in the fixed default (sections 5.2 and 5.4):
    /// opencode `<server>_`, pi `mcp__<server, - as _>__`. copilot has none until its name is measured.
    fn eigener_praefix(self) -> Option<&'static str> {
        match self {
            Harness::Copilot => None,
            Harness::Opencode => Some("such-mcp_"),
            Harness::Pi => Some("mcp__such_mcp__"),
        }
    }

    /// The prefix of the tools of the hub server [`regeln::HUB_SERVER`] in the fixed default (section 5.2, addendum of
    /// 18.12.2026), in the same forms as [`Harness::eigener_praefix`].
    fn hub_praefix(self) -> Option<&'static str> {
        match self {
            Harness::Copilot => None,
            Harness::Opencode => Some("werkbank_"),
            Harness::Pi => Some("mcp__werkbank__"),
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
#[derive(Clone, Copy)]
enum Klasse {
    Lesen,
    Sonst,
    /// Writes; the name of the path field.
    Schreiben(&'static str),
    Shell,
}

impl Klasse {
    /// The value of the field `werkzeugklasse` of the log line (section 15.1).
    fn name(self) -> &'static str {
        match self {
            Klasse::Lesen => "lesen",
            Klasse::Sonst => "sonst",
            Klasse::Schreiben(_) => "schreiben",
            Klasse::Shell => "shell",
        }
    }
}

const P: Klasse = Klasse::Schreiben("path");

/// Table 1 of copilot (section 4.1): the names at run time and the names of Claude Code.
const COPILOT: [(&str, Klasse); 26] = [
    ("view", Klasse::Lesen),
    ("Read", Klasse::Lesen),
    ("glob", Klasse::Lesen),
    ("Glob", Klasse::Lesen),
    ("grep", Klasse::Lesen),
    ("rg", Klasse::Lesen),
    ("Grep", Klasse::Lesen),
    ("create", P),
    ("Write", P),
    ("edit", P),
    ("str_replace_editor", P),
    ("Edit", P),
    ("bash", Klasse::Shell),
    ("powershell", Klasse::Shell),
    ("Bash", Klasse::Shell),
    ("ask_user", Klasse::Sonst),
    ("AskUserQuestion", Klasse::Sonst),
    ("task", Klasse::Sonst),
    ("Agent", Klasse::Sonst),
    ("Task", Klasse::Sonst),
    ("web_fetch", Klasse::Sonst),
    ("WebFetch", Klasse::Sonst),
    ("web_search", Klasse::Sonst),
    ("WebSearch", Klasse::Sonst),
    ("update_todo", Klasse::Sonst),
    ("TodoWrite", Klasse::Sonst),
];

/// Table 1 of pi (section 4.2).
const PI: [(&str, Klasse); 8] = [
    ("read", Klasse::Lesen),
    ("grep", Klasse::Lesen),
    ("find", Klasse::Lesen),
    ("ls", Klasse::Lesen),
    ("write", P),
    ("edit", P),
    ("bash", Klasse::Shell),
    ("powershell", Klasse::Shell),
];

/// Table 1 of opencode 1.19.5 (section 4.3).
const OPENCODE: [(&str, Klasse); 11] = [
    ("read", Klasse::Lesen),
    ("glob", Klasse::Lesen),
    ("grep", Klasse::Lesen),
    ("write", Klasse::Schreiben("filePath")),
    ("edit", Klasse::Schreiben("filePath")),
    ("bash", Klasse::Shell),
    ("question", Klasse::Sonst),
    ("skill", Klasse::Sonst),
    ("task", Klasse::Sonst),
    ("todowrite", Klasse::Sonst),
    ("webfetch", Klasse::Sonst),
];

/// The entry of the table of `harness` that `name` hits, byte for byte, with its class.
fn eintrag(harness: Harness, name: &str) -> Option<(&'static str, Klasse)> {
    let tabelle: &[(&'static str, Klasse)] = match harness {
        Harness::Copilot => &COPILOT,
        Harness::Pi => &PI,
        Harness::Opencode => &OPENCODE,
    };
    tabelle.iter().copied().find(|(n, _)| *n == name)
}

/// What the log line of section 15.1 says about an event, beside the decision: only fixed texts of this crate, never a
/// value of the input (G-16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Einordnung {
    /// The harness of the event.
    pub harness: Harness,
    /// The entry of the tool table that the name hit; `None` for an MCP tool and an unknown tool.
    pub werkzeug: Option<&'static str>,
    /// `lesen`, `schreiben`, `shell`, `sonst` or `mcp`; `None` for an unknown tool.
    pub klasse: Option<&'static str>,
}

/// The entry and class of `ereignis` under `regeln`, for the log line (section 15.1).
#[must_use]
pub fn einordnen(regeln: &Regeln, ereignis: &Ereignis) -> Einordnung {
    let (werkzeug, klasse) = match eintrag(ereignis.harness, &ereignis.werkzeug) {
        Some((n, k)) => (Some(n), Some(k.name())),
        None if mcp(regeln, ereignis) => (None, Some("mcp")),
        None => (None, None),
    };
    Einordnung {
        harness: ereignis.harness,
        werkzeug,
        klasse,
    }
}

/// Whether the event names an MCP tool of the own server of the fixed default or of a server in `mcp` of the rules
/// (section 5.2).
fn mcp(regeln: &Regeln, ereignis: &Ereignis) -> bool {
    let harness = ereignis.harness;
    let name = &ereignis.werkzeug;
    harness
        .eigener_praefix()
        .is_some_and(|p| regeln::werkzeug_mit_praefix(name, p))
        || harness
            .hub_praefix()
            .is_some_and(|p| regeln::werkzeug_mit_praefix(name, p))
        || harness
            .mcp_trenner()
            .is_some_and(|t| regeln.mcp_erlaubt(name, t))
}

/// Decides about `ereignis` under `regeln` (section 5.1, stages 5 to 11, with the push stage 9a between 9 and 10). The same
/// rules and the same event give the same decision on every platform.
#[must_use]
pub fn entscheide(regeln: &Regeln, ereignis: &Ereignis) -> Entscheidung {
    let Some((_, klasse)) = eintrag(ereignis.harness, &ereignis.werkzeug) else {
        return if mcp(regeln, ereignis) {
            Entscheidung::Erlaubt
        } else {
            Entscheidung::Abgelehnt(Code::WerkzeugUnbekannt)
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
            Some(b) => match push::pruefe_befehl(b) {
                Some(c) => Entscheidung::Abgelehnt(Code::Push(c)),
                None if regeln.gesperrt(b) => Entscheidung::Abgelehnt(Code::BefehlGesperrt),
                None => Entscheidung::Erlaubt,
            },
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

    /// Stage 9a: every shell tool of every harness asks the push stage after stage 9 and before the deny list of stage 10;
    /// a hit ends the decision, a command without a hit goes on to stage 10.
    #[test]
    fn push_stufe_zwischen_9_und_10() {
        use crate::push::Code as P;
        let shell = [
            (Harness::Copilot, "bash powershell Bash"),
            (Harness::Pi, "bash powershell"),
            (Harness::Opencode, "bash"),
        ];
        for (h, namen) in shell {
            for n in namen.split(' ') {
                let c = |b: &str| ent(h, n, &json!({"command": b}));
                for (b, code) in [
                    ("export GIT_CONFIG_COUNT=1", P::GitConfigEnv),
                    ("git -c core.hooksPath=/tmp/h push", P::Hookpfad),
                    ("git push --no-verify origin main", P::NoVerify),
                    ("git push origin $ZWEIG", P::Unklar),
                    ("sudo git push --no-verify", P::NoVerify),
                    ("git commit -n -m Beispiel", P::CommitNoVerify),
                    ("git commit --no-verify", P::CommitNoVerify),
                    ("sudo git commit -an -m Beispiel", P::CommitNoVerify),
                ] {
                    assert_eq!(c(b), Entscheidung::Abgelehnt(Code::Push(code)), "{n}: {b}");
                }
                assert_eq!(c("git push origin main"), ERLAUBT, "{n}");
                assert_eq!(c("git status"), ERLAUBT, "{n}");
                assert_eq!(c("git commit -m \"-n\""), ERLAUBT, "{n}");
                assert_eq!(c("git commit --amend"), ERLAUBT, "{n}");
                assert_eq!(c("git log -n 3"), ERLAUBT, "{n}");
                assert_eq!(c("sudo git status"), GESPERRT, "{n}");
                assert_eq!(c("su -c 'git push origin main'"), GESPERRT, "{n}");
            }
        }
        for (h, n) in [
            (Harness::Copilot, "view"),
            (Harness::Pi, "write"),
            (Harness::Opencode, "task"),
        ] {
            let a =
                json!({"path": "a.txt", "filePath": "a.txt", "command": "git push --no-verify"});
            assert_eq!(ent(h, n, &a), ERLAUBT, "{n}");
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

    /// The fixed default lets the tools of the hub server `werkbank` through for pi and opencode, not for copilot, and no
    /// near name (section 5.2, addendum of 18.12.2026).
    #[test]
    fn hub_server_in_der_vorgabe() {
        let e = |h, w: &str| ent(h, w, &json!({}));
        assert_eq!(e(Harness::Pi, "mcp__werkbank__gateway__jira_get"), ERLAUBT);
        assert_eq!(e(Harness::Opencode, "werkbank_gateway__jira_get"), ERLAUBT);
        for (h, w) in [
            (Harness::Copilot, "werkbank-gateway__jira_get"),
            (Harness::Copilot, "mcp__werkbank__gateway__jira_get"),
            (Harness::Pi, "mcp__werkbank__"),
            (Harness::Pi, "mcp__werkbank___a"),
            (Harness::Pi, "mcp__werkbank_x__a"),
            (Harness::Pi, "mcp__Werkbank__a"),
            (Harness::Pi, "werkbank_gateway__jira_get"),
            (Harness::Opencode, "werkbank-x_a"),
            (Harness::Opencode, "werkbank_"),
            (Harness::Opencode, "mcp__werkbank__a"),
        ] {
            assert_eq!(e(h, w), UNBEKANNT, "{w}");
        }
    }

    /// The fixed default lets the tools of the own server through for pi and opencode, not for copilot, and nothing of
    /// any other server (sections 5.2 and 5.4).
    #[test]
    fn eigener_server_in_der_vorgabe() {
        let e = |h, w: &str| ent(h, w, &json!({}));
        assert_eq!(e(Harness::Pi, "mcp__such_mcp__brain_suche"), ERLAUBT);
        assert_eq!(e(Harness::Pi, "mcp__such_mcp__a"), ERLAUBT);
        assert_eq!(e(Harness::Opencode, "such-mcp_brain_suche"), ERLAUBT);
        assert_eq!(e(Harness::Opencode, "such-mcp_9"), ERLAUBT);
        let abgelehnt = [
            (Harness::Copilot, "such-mcp-brain_suche"),
            (Harness::Copilot, "such-mcp_brain_suche"),
            (Harness::Copilot, "mcp__such_mcp__brain_suche"),
            (Harness::Pi, "mcp__such_mcp_x__brain_suche"),
            (Harness::Pi, "mcp__fremd__brain_suche"),
            (Harness::Pi, "mcp__such_mcp__"),
            (Harness::Pi, "mcp__such_mcp___a"),
            (Harness::Pi, "mcp__such_mcp_brain_suche"),
            (Harness::Pi, "mcp_such_mcp__brain_suche"),
            (Harness::Pi, "mcp__such-mcp__brain_suche"),
            (Harness::Pi, "MCP__such_mcp__brain_suche"),
            (Harness::Pi, "mcp__SUCH_MCP__brain_suche"),
            (Harness::Pi, "mcp__such_mcp__a b"),
            (Harness::Pi, "such-mcp_brain_suche"),
            (Harness::Pi, "brain_suche"),
            (Harness::Opencode, "such_mcp_brain_suche"),
            (Harness::Opencode, "such-mcp-brain_suche"),
            (Harness::Opencode, "such-mcp_"),
            (Harness::Opencode, "Such-mcp_brain_suche"),
            (Harness::Opencode, "such-mcp-x_brain_suche"),
            (Harness::Opencode, "fremd_brain_suche"),
            (Harness::Opencode, "mcp__such_mcp__brain_suche"),
        ];
        for (h, w) in abgelehnt {
            assert_eq!(e(h, w), UNBEKANNT, "{w}");
        }
        assert_eq!(Harness::Copilot.eigener_praefix(), None);
        assert_eq!(Harness::Copilot.hub_praefix(), None);
        assert_eq!(
            Harness::Opencode.hub_praefix(),
            Some(format!("{}_", regeln::HUB_SERVER).as_str())
        );
        assert_eq!(
            Harness::Pi.hub_praefix(),
            Some(format!("mcp__{}__", regeln::HUB_SERVER).as_str())
        );
        assert_eq!(
            Harness::Opencode.eigener_praefix(),
            Some(format!("{}_", regeln::EIGENER_SERVER).as_str())
        );
        assert_eq!(
            Harness::Pi.eigener_praefix(),
            Some(format!("mcp__{}__", regeln::EIGENER_SERVER.replace('-', "_")).as_str())
        );
        let r = Regeln::aus_datei(br#"{"fassung":1,"sperrliste":[],"mcp":["such-mcp"]}"#)
            .expect("rules");
        let mit =
            |h, w: &str| entscheide(&r, &Ereignis::neu(h, w, Map::new(), CWD).expect("event"));
        assert_eq!(mit(Harness::Copilot, "such-mcp-brain_suche"), ERLAUBT);
        assert_eq!(mit(Harness::Pi, "mcp__such_mcp__brain_suche"), ERLAUBT);
        assert_eq!(mit(Harness::Opencode, "such-mcp_brain_suche"), ERLAUBT);
        assert_eq!(mit(Harness::Pi, "mcp__such_mcp_x__brain_suche"), UNBEKANNT);
        let e = |w: &str| {
            einordnen(
                &Regeln::vorgabe(),
                &Ereignis::neu(Harness::Pi, w, Map::new(), CWD).expect("event"),
            )
            .klasse
        };
        assert_eq!(e("mcp__such_mcp__brain_suche"), Some("mcp"));
        assert_eq!(e("mcp__fremd__brain_suche"), None);
    }

    /// The log line names the entry of the table and its class, `mcp` for an MCP tool of a listed server, and nothing for an
    /// unknown tool (section 15.1).
    #[test]
    fn einordnung_fuer_die_zeile() {
        let r = Regeln::aus_datei(br#"{"fassung":1,"sperrliste":[],"mcp":["s"]}"#).expect("rules");
        let e = |h, w: &str| einordnen(&r, &Ereignis::neu(h, w, Map::new(), CWD).expect("event"));
        let ein = |h, w, k| Einordnung {
            harness: h,
            werkzeug: w,
            klasse: k,
        };
        let faelle = [
            (Harness::Copilot, "view", Some("view"), Some("lesen")),
            (Harness::Copilot, "Write", Some("Write"), Some("schreiben")),
            (
                Harness::Copilot,
                "str_replace_editor",
                Some("str_replace_editor"),
                Some("schreiben"),
            ),
            (Harness::Copilot, "Bash", Some("Bash"), Some("shell")),
            (
                Harness::Copilot,
                "AskUserQuestion",
                Some("AskUserQuestion"),
                Some("sonst"),
            ),
            (Harness::Copilot, "s-a", None, Some("mcp")),
            (Harness::Copilot, "s_a", None, None),
            (Harness::Copilot, "apply_patch", None, None),
            (Harness::Pi, "write", Some("write"), Some("schreiben")),
            (Harness::Pi, "ls", Some("ls"), Some("lesen")),
            (Harness::Pi, "s_a", None, None),
            (Harness::Opencode, "edit", Some("edit"), Some("schreiben")),
            (
                Harness::Opencode,
                "webfetch",
                Some("webfetch"),
                Some("sonst"),
            ),
            (Harness::Opencode, "bash", Some("bash"), Some("shell")),
            (Harness::Opencode, "s_a", None, Some("mcp")),
            (Harness::Opencode, "list", None, None),
        ];
        for (h, w, werkzeug, klasse) in faelle {
            assert_eq!(e(h, w), ein(h, werkzeug, klasse), "{w}");
        }
        assert_eq!(
            einordnen(
                &Regeln::vorgabe(),
                &Ereignis::neu(Harness::Copilot, "s-a", Map::new(), CWD).expect("event")
            ),
            ein(Harness::Copilot, None, None)
        );
        assert_eq!(
            [Harness::Copilot, Harness::Pi, Harness::Opencode].map(Harness::name),
            ["copilot", "pi", "opencode"]
        );
    }

    #[test]
    fn cwd_muss_absolut_sein() {
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "C:\\p").is_some());
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "p").is_none());
        assert!(Ereignis::neu(Harness::Pi, "read", Map::new(), "").is_none());
    }
}
