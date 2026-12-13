//! The setup of the hooks per door stage (contract `rust/spec/gate`, section 13a, G9): the call
//! `wb-gate einrichtung --harness <name> --stufe <name>` and the pure function [`einrichtung`] behind it.
//!
//! The stage is an input with five names; an unknown name is refused (fail closed), `aus` has no run. The setup is the same on
//! every stage that has a run; the only exception is opencode on a wide stage, which stays refused until the measurement M6.
//! The decision of `pruefe` never depends on the stage: this module is not called by it. The call reads no stdin, no file and no
//! environment, and its line holds fixed texts and the checked name of the stage only.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};

/// The name of the call.
pub const AUFRUF: &str = "einrichtung";

/// The upper bound of the line of a setup, in bytes with `\n` (section 13a.3; the 200 bytes of section 6.1 hold for `pruefe`).
pub const ZEILE_HOECHSTENS: usize = 512;

/// A stage with a run, from strict to wide. `aus` is no stage of this type: it has no run ([`Fehler::StufeAus`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stufe {
    /// `sandbox` (group strict).
    Sandbox,
    /// `werkzeuge` (group strict).
    Werkzeuge,
    /// `dateien` (group wide).
    Dateien,
    /// `alles` (group wide).
    Alles,
}

impl Stufe {
    /// Reads a name byte for byte: `aus` is [`Fehler::StufeAus`], every other text outside the five names
    /// [`Fehler::StufeUnbekannt`].
    ///
    /// # Errors
    ///
    /// [`Fehler::StufeAus`] or [`Fehler::StufeUnbekannt`].
    pub fn lesen(name: &str) -> Result<Stufe, Fehler> {
        match name {
            "sandbox" => Ok(Stufe::Sandbox),
            "werkzeuge" => Ok(Stufe::Werkzeuge),
            "dateien" => Ok(Stufe::Dateien),
            "alles" => Ok(Stufe::Alles),
            "aus" => Err(Fehler::StufeAus),
            _ => Err(Fehler::StufeUnbekannt),
        }
    }

    /// The name of the stage.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Stufe::Sandbox => "sandbox",
            Stufe::Werkzeuge => "werkzeuge",
            Stufe::Dateien => "dateien",
            Stufe::Alles => "alles",
        }
    }

    /// Whether the stage belongs to the wide group (`dateien`, `alles`): home of the person readable and writable, network open.
    #[must_use]
    pub fn weit(self) -> bool {
        matches!(self, Stufe::Dateien | Stufe::Alles)
    }
}

/// A harness with a setup (section 13a.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harness {
    /// copilot: the policy file in the enclosure, profile with uid 0.
    Copilot,
    /// pi: `--no-extensions -e <shell> [-e <recall shell>] -e builtin:mcp --no-approve`.
    Pi,
    /// opencode 1.19.5: the system file with the plugin of the shell.
    Opencode,
}

impl Harness {
    /// Reads a name byte for byte; `None` is [`Fehler::HarnessUnbekannt`].
    #[must_use]
    pub fn lesen(name: &str) -> Option<Harness> {
        match name {
            "copilot" => Some(Harness::Copilot),
            "pi" => Some(Harness::Pi),
            "opencode" => Some(Harness::Opencode),
            _ => None,
        }
    }

    /// The name of the harness.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Harness::Copilot => "copilot",
            Harness::Pi => "pi",
            Harness::Opencode => "opencode",
        }
    }
}

/// The codes of the call `einrichtung` (section 13a.3); `pruefe` never gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fehler {
    /// `gate.harness_unbekannt`: a harness without a setup.
    HarnessUnbekannt,
    /// `gate.stufe_aus`: the stage `aus`, no run.
    StufeAus,
    /// `gate.stufe_unbekannt`: a text outside the five names.
    StufeUnbekannt,
    /// `gate.stufe_nicht_eingerichtet`: the stage has no setup for this harness (opencode on a wide stage until M6).
    StufeNichtEingerichtet,
}

impl Fehler {
    /// The name of the code.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Fehler::HarnessUnbekannt => "gate.harness_unbekannt",
            Fehler::StufeAus => "gate.stufe_aus",
            Fehler::StufeUnbekannt => "gate.stufe_unbekannt",
            Fehler::StufeNichtEingerichtet => "gate.stufe_nicht_eingerichtet",
        }
    }

    /// The fixed reason of the table in section 13a.3 (ASCII), for a starter that shows the code.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Fehler::HarnessUnbekannt => "Harness ohne Einrichtung",
            Fehler::StufeAus => "Stufe aus: kein Lauf",
            Fehler::StufeUnbekannt => "Stufe unbekannt",
            Fehler::StufeNichtEingerichtet => "Stufe fuer diesen Harness nicht eingerichtet",
        }
    }
}

/// The setup of one harness on one stage with a run (table of section 13a.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Einrichtung {
    /// The harness.
    pub harness: Harness,
    /// The stage.
    pub stufe: Stufe,
}

impl Einrichtung {
    /// The arguments the starter adds to the command of the harness when it starts without the recall shell (also the
    /// pre-run of pi); a member with `@` is a key of a file of the installation. Case G-50 binds them to the start.
    #[must_use]
    pub fn argv(self) -> &'static [&'static str] {
        match self.harness {
            Harness::Pi => &[
                "--no-extensions",
                "-e",
                "@huelle_pi",
                "-e",
                "builtin:mcp",
                "--no-approve",
            ],
            Harness::Copilot | Harness::Opencode => &[],
        }
    }

    /// The arguments of [`Einrichtung::argv`] for a start with the recall shell: `-e @recall_pi` right after the shell of
    /// the gate, so its handler of `tool_call` comes first. Empty for a harness without a recall shell.
    #[must_use]
    pub fn argv_mit_recall(self) -> &'static [&'static str] {
        match self.harness {
            Harness::Pi => &[
                "--no-extensions",
                "-e",
                "@huelle_pi",
                "-e",
                "@recall_pi",
                "-e",
                "builtin:mcp",
                "--no-approve",
            ],
            Harness::Copilot | Harness::Opencode => &[],
        }
    }

    /// The data files bound read only, as (source key, target in the enclosure).
    #[must_use]
    pub fn daten(self) -> &'static [(&'static str, &'static str)] {
        match self.harness {
            Harness::Copilot => &[(
                "@policy_copilot",
                "/etc/github-copilot/policy.d/wb-gate.json",
            )],
            Harness::Opencode => &[("@opencode_json", "/etc/opencode/opencode.json")],
            Harness::Pi => &[],
        }
    }

    /// Whether the profile runs with uid 0 and gid 0 (only copilot, contract `start`).
    #[must_use]
    pub fn uid0(self) -> bool {
        self.harness == Harness::Copilot
    }

    /// The environment the starter sets, as (name, value).
    #[must_use]
    pub fn umgebung(self) -> &'static [(&'static str, &'static str)] {
        match self.harness {
            Harness::Opencode => &[("OPENCODE_DISABLE_PROJECT_CONFIG", "1")],
            Harness::Copilot | Harness::Pi => &[],
        }
    }

    /// The names the starter must not set. For `opencode` besides `OPENCODE_PURE` the three variables that move its
    /// configuration away from the read-only places of the enclosure: `OPENCODE_TEST_MANAGED_CONFIG_DIR` replaces
    /// `/etc/opencode`, `OPENCODE_CONFIG_DIR` adds a folder with plugins, `OPENCODE_CONFIG` adds a file (contract `start`,
    /// "Konfigurationsorte"). `OPENCODE_CONFIG_CONTENT` is not among them: the starter sets it with a fixed value.
    #[must_use]
    pub fn umgebung_verboten(self) -> &'static [&'static str] {
        match self.harness {
            Harness::Opencode => &[
                "OPENCODE_PURE",
                "OPENCODE_TEST_MANAGED_CONFIG_DIR",
                "OPENCODE_CONFIG_DIR",
                "OPENCODE_CONFIG",
            ],
            Harness::Copilot | Harness::Pi => &[],
        }
    }

    /// The line of section 13a.3: one JSON object with sorted keys, without white space, ASCII, with `\n`.
    #[must_use]
    pub fn zeile(self) -> String {
        let daten: Vec<String> = self
            .daten()
            .iter()
            .map(|(quelle, ziel)| {
                format!("{{\"quelle\":{},\"ziel\":{}}}", text(quelle), text(ziel))
            })
            .collect();
        let umgebung: Vec<String> = self
            .umgebung()
            .iter()
            .map(|(name, wert)| format!("{}:{}", text(name), text(wert)))
            .collect();
        format!(
            "{{\"argv\":{},\"argv_mit_recall\":{},\"daten\":[{}],\"fassung\":1,\"harness\":{},\"stufe\":{},\"uid0\":{},\"umgebung\":{{{}}},\"umgebung_verboten\":{}}}\n",
            liste(self.argv()),
            liste(self.argv_mit_recall()),
            daten.join(","),
            text(self.harness.name()),
            text(self.stufe.name()),
            self.uid0(),
            umgebung.join(","),
            liste(self.umgebung_verboten()),
        )
    }
}

/// A JSON string of a fixed ASCII text.
fn text(s: &str) -> String {
    format!("\"{s}\"")
}

/// A JSON list of fixed ASCII texts.
fn liste(l: &[&str]) -> String {
    let teile: Vec<String> = l.iter().map(|s| text(s)).collect();
    format!("[{}]", teile.join(","))
}

/// The setup of `harness` on `stufe` (section 13a.2). Order of the checks: harness, stage, the refusal of a stage.
///
/// # Errors
///
/// One of the four codes of [`Fehler`].
pub fn einrichtung(harness: &str, stufe: &str) -> Result<Einrichtung, Fehler> {
    let harness = Harness::lesen(harness).ok_or(Fehler::HarnessUnbekannt)?;
    let stufe = Stufe::lesen(stufe)?;
    if harness == Harness::Opencode && stufe.weit() {
        return Err(Fehler::StufeNichtEingerichtet);
    }
    Ok(Einrichtung { harness, stufe })
}

/// The answer of the call: exit code, stdout and stderr.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antwort {
    /// The exit code: 0 setup, 1 code, 64 call.
    pub rc: u8,
    /// The line of the setup, or empty.
    pub stdout: String,
    /// `wb-gate: <code>\n`, or empty.
    pub stderr: String,
}

/// The answer to the arguments after the name of the program; `None` when the first argument is not `einrichtung` (then the
/// call belongs to [`crate::programm`]). The options stand in any order, each exactly once with exactly one value.
#[must_use]
pub fn antwort(argumente: &[OsString]) -> Option<Antwort> {
    let (erstes, rest) = argumente.split_first()?;
    if erstes.to_str() != Some(AUFRUF) {
        return None;
    }
    let Some((harness, stufe)) = optionen(rest) else {
        return Some(Antwort {
            rc: 64,
            stdout: String::new(),
            stderr: "wb-gate: gate.aufruf\n".to_owned(),
        });
    };
    // A value that is not UTF-8 is no name of the table: unknown, in the order of the checks.
    let harness = harness.to_str().unwrap_or("");
    let stufe = stufe.to_str().unwrap_or("");
    Some(match einrichtung(harness, stufe) {
        Ok(e) => Antwort {
            rc: 0,
            stdout: e.zeile(),
            stderr: String::new(),
        },
        Err(f) => Antwort {
            rc: 1,
            stdout: String::new(),
            stderr: format!("wb-gate: {}\n", f.name()),
        },
    })
}

/// `--harness` and `--stufe`, each exactly once with one value; `None` for every other form.
fn optionen(rest: &[OsString]) -> Option<(&OsStr, &OsStr)> {
    let (mut harness, mut stufe) = (None, None);
    for paar in rest.chunks(2) {
        let [name, wert] = paar else {
            return None;
        };
        let platz = match name.to_str() {
            Some("--harness") => &mut harness,
            Some("--stufe") => &mut stufe,
            _ => return None,
        };
        if platz.replace(wert.as_os_str()).is_some() {
            return None;
        }
    }
    Some((harness?, stufe?))
}

/// Runs the call `einrichtung` when it is one: writes stdout and stderr and returns the exit code. A failing write changes
/// nothing; the line is short and the starter reads the exit code first.
#[must_use]
pub fn ausfuehren(argumente: &[OsString]) -> Option<u8> {
    let a = antwort(argumente)?;
    let _ = io::stdout().lock().write_all(a.stdout.as_bytes());
    let _ = io::stderr().lock().write_all(a.stderr.as_bytes());
    Some(a.rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STUFEN: [&str; 4] = ["sandbox", "werkzeuge", "dateien", "alles"];

    fn a(teile: &[&str]) -> Option<Antwort> {
        let v: Vec<OsString> = teile.iter().map(OsString::from).collect();
        antwort(&v)
    }

    fn code(rc: u8, c: &str) -> Antwort {
        Antwort {
            rc,
            stdout: String::new(),
            stderr: format!("wb-gate: {c}\n"),
        }
    }

    #[test]
    fn stufen() {
        for name in STUFEN {
            assert_eq!(Stufe::lesen(name).map(Stufe::name), Ok(name));
        }
        assert_eq!(Stufe::lesen("aus"), Err(Fehler::StufeAus));
        for name in [
            "", "Sandbox", "sandbox ", " sandbox", "aus2", "AUS", "streng",
        ] {
            assert_eq!(Stufe::lesen(name), Err(Fehler::StufeUnbekannt), "{name:?}");
        }
        let weit: Vec<bool> = STUFEN
            .iter()
            .map(|s| Stufe::lesen(s).map(Stufe::weit))
            .collect::<Result<_, _>>()
            .expect("stages");
        assert_eq!(weit, [false, false, true, true]);
    }

    #[test]
    fn codes_und_gruende() {
        let alle = [
            Fehler::HarnessUnbekannt,
            Fehler::StufeAus,
            Fehler::StufeUnbekannt,
            Fehler::StufeNichtEingerichtet,
        ];
        let namen: Vec<&str> = alle.iter().map(|f| f.name()).collect();
        assert_eq!(
            namen,
            [
                "gate.harness_unbekannt",
                "gate.stufe_aus",
                "gate.stufe_unbekannt",
                "gate.stufe_nicht_eingerichtet"
            ]
        );
        let gruende: Vec<&str> = alle.iter().map(|f| f.grund()).collect();
        assert_eq!(
            gruende,
            [
                "Harness ohne Einrichtung",
                "Stufe aus: kein Lauf",
                "Stufe unbekannt",
                "Stufe fuer diesen Harness nicht eingerichtet"
            ]
        );
    }

    #[test]
    fn reihenfolge() {
        assert_eq!(einrichtung("claude", "aus"), Err(Fehler::HarnessUnbekannt));
        assert_eq!(einrichtung("claude", "x"), Err(Fehler::HarnessUnbekannt));
        assert_eq!(einrichtung("opencode", "aus"), Err(Fehler::StufeAus));
        assert_eq!(einrichtung("opencode", "x"), Err(Fehler::StufeUnbekannt));
        assert_eq!(
            einrichtung("opencode", "dateien"),
            Err(Fehler::StufeNichtEingerichtet)
        );
        assert_eq!(
            einrichtung("opencode", "werkzeuge"),
            Ok(Einrichtung {
                harness: Harness::Opencode,
                stufe: Stufe::Werkzeuge
            })
        );
    }

    #[test]
    fn zeilen_gleich_auf_jeder_stufe() {
        for h in ["copilot", "pi", "opencode"] {
            let mut ohne_stufe = Vec::new();
            for s in STUFEN {
                let Ok(e) = einrichtung(h, s) else {
                    continue;
                };
                let z = e.zeile();
                assert!(z.is_ascii() && z.ends_with('\n') && z.len() <= ZEILE_HOECHSTENS);
                let v: serde_json::Value = serde_json::from_str(&z).expect("JSON");
                assert_eq!(v["stufe"], s);
                assert_eq!(v["harness"], h);
                ohne_stufe.push(z.replace(&format!("\"stufe\":\"{s}\""), ""));
            }
            assert!(ohne_stufe.len() >= 2, "{h}");
            assert!(ohne_stufe.windows(2).all(|w| w[0] == w[1]), "{h}");
        }
    }

    #[test]
    fn aufruf() {
        assert_eq!(a(&["pruefe"]), None);
        assert_eq!(a(&[]), None);
        assert_eq!(
            a(&["Einrichtung", "--harness", "pi", "--stufe", "sandbox"]),
            None
        );
        for teile in [
            &["einrichtung"][..],
            &["einrichtung", "--harness", "pi"],
            &["einrichtung", "--stufe", "sandbox"],
            &["einrichtung", "--harness", "pi", "--stufe"],
            &["einrichtung", "--harness", "pi", "--stufe", "sandbox", "x"],
            &[
                "einrichtung",
                "--harness",
                "pi",
                "--harness",
                "pi",
                "--stufe",
                "sandbox",
            ],
            &[
                "einrichtung",
                "--harness",
                "pi",
                "--stufe",
                "sandbox",
                "--stufe",
                "sandbox",
            ],
            &[
                "einrichtung",
                "--harness",
                "pi",
                "--stufe",
                "sandbox",
                "--plattform",
                "linux",
            ],
            &["einrichtung", "--harness=pi", "--stufe", "sandbox"],
        ] {
            assert_eq!(a(teile), Some(code(64, "gate.aufruf")), "{teile:?}");
        }
        let gut = a(&["einrichtung", "--stufe", "alles", "--harness", "pi"]).expect("call");
        assert_eq!((gut.rc, gut.stderr.as_str()), (0, ""));
        assert!(gut.stdout.contains("\"stufe\":\"alles\""));
        assert_eq!(
            a(&["einrichtung", "--harness", "pi", "--stufe", "aus"]),
            Some(code(1, "gate.stufe_aus"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn kein_unicode() {
        use std::os::unix::ffi::OsStringExt;
        let roh = OsString::from_vec(vec![0xff]);
        let mit = |harness: OsString, stufe: OsString| {
            antwort(&[
                OsString::from("einrichtung"),
                OsString::from("--harness"),
                harness,
                OsString::from("--stufe"),
                stufe,
            ])
        };
        assert_eq!(
            mit(roh.clone(), OsString::from("aus")),
            Some(code(1, "gate.harness_unbekannt"))
        );
        assert_eq!(
            mit(OsString::from("pi"), roh.clone()),
            Some(code(1, "gate.stufe_unbekannt"))
        );
        assert_eq!(
            antwort(&[roh, OsString::from("--harness")]),
            None,
            "a first argument that is not UTF-8 belongs to the program"
        );
    }
}
