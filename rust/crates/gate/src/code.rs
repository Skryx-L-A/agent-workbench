//! The codes of a refusal or an error (contract `rust/spec/gate`, section 6.2): name, fixed reason and exit code per format.

/// One code of section 6.2 except `gate.aufruf`, which has no line on stdout (see [`crate::ausgabe::aufruf`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// `gate.werkzeug_unbekannt`: a tool outside the table of its harness and no MCP tool of a listed server.
    WerkzeugUnbekannt,
    /// `gate.argumente`: the path field or the field `command` is missing or has the wrong type.
    Argumente,
    /// `gate.pfad_ausserhalb`: a writing tool names a path outside the working folder.
    PfadAusserhalb,
    /// `gate.befehl_gesperrt`: a shell command starts with an entry of the deny list.
    BefehlGesperrt,
    /// `gate.push_…` and `gate.commit_no_verify`: the push stage between stages 9 and 10 found a way around the hooks of git
    /// (section 5.1, stage 9a).
    Push(crate::push::Code),
    /// `gate.frist`: no decision within 2000 ms.
    Frist,
    /// `gate.eingabe`: stdin is no strict JSON object of the form of its format.
    Eingabe,
    /// `gate.eingabe_gross`: stdin has more than 8 MiB.
    EingabeGross,
    /// `gate.regeln`: the rules file cannot be read or is not valid.
    Regeln,
    /// `gate.intern`: a panic in the shell of the program.
    Intern,
}

impl Code {
    /// The name of the code, for example `gate.eingabe`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Code::WerkzeugUnbekannt => "gate.werkzeug_unbekannt",
            Code::Argumente => "gate.argumente",
            Code::PfadAusserhalb => "gate.pfad_ausserhalb",
            Code::BefehlGesperrt => "gate.befehl_gesperrt",
            Code::Push(c) => c.name(),
            Code::Frist => "gate.frist",
            Code::Eingabe => "gate.eingabe",
            Code::EingabeGross => "gate.eingabe_gross",
            Code::Regeln => "gate.regeln",
            Code::Intern => "gate.intern",
        }
    }

    /// The fixed reason (ASCII, no value of the input).
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Code::WerkzeugUnbekannt => "Werkzeug unbekannt",
            Code::Argumente => "Argumente unvollstaendig",
            Code::PfadAusserhalb => "Pfad ausserhalb des Arbeitsordners",
            Code::BefehlGesperrt => "Befehl gesperrt",
            Code::Push(c) => c.grund(),
            Code::Frist => "Frist ueberschritten",
            Code::Eingabe => "Eingabe ungueltig",
            Code::EingabeGross => "Eingabe zu gross",
            Code::Regeln => "Regeln nicht lesbar",
            Code::Intern => "Interner Fehler",
        }
    }

    /// The exit code in the format `copilot`: 0 for a refusal, 2 for an error (copilot then blocks the call).
    #[must_use]
    pub fn rc_copilot(self) -> u8 {
        match self {
            Code::WerkzeugUnbekannt
            | Code::Argumente
            | Code::PfadAusserhalb
            | Code::BefehlGesperrt
            | Code::Push(_) => 0,
            Code::Frist | Code::Eingabe | Code::EingabeGross | Code::Regeln | Code::Intern => 2,
        }
    }

    /// The exit code in the format `wb`: 1 for a refusal and for `gate.frist`, otherwise the code of the error.
    #[must_use]
    pub fn rc_wb(self) -> u8 {
        match self {
            Code::WerkzeugUnbekannt
            | Code::Argumente
            | Code::PfadAusserhalb
            | Code::BefehlGesperrt
            | Code::Push(_)
            | Code::Frist => 1,
            Code::Eingabe | Code::EingabeGross => 65,
            Code::Regeln => 66,
            Code::Intern => 70,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Code;
    use crate::push::Code as P;

    /// The table of section 6.2, row by row.
    #[test]
    fn tabelle_des_vertrags() {
        let zeilen = [
            (
                Code::WerkzeugUnbekannt,
                "gate.werkzeug_unbekannt",
                "Werkzeug unbekannt",
                0,
                1,
            ),
            (
                Code::Argumente,
                "gate.argumente",
                "Argumente unvollstaendig",
                0,
                1,
            ),
            (
                Code::PfadAusserhalb,
                "gate.pfad_ausserhalb",
                "Pfad ausserhalb des Arbeitsordners",
                0,
                1,
            ),
            (
                Code::BefehlGesperrt,
                "gate.befehl_gesperrt",
                "Befehl gesperrt",
                0,
                1,
            ),
            (
                Code::Push(P::GitConfigEnv),
                "gate.push_git_config_env",
                "GIT_CONFIG im Befehl",
                0,
                1,
            ),
            (
                Code::Push(P::Hookpfad),
                "gate.push_hookpfad",
                "Hookpfad im Aufruf ueberschrieben",
                0,
                1,
            ),
            (
                Code::Push(P::NoVerify),
                "gate.push_no_verify",
                "Push ohne Hooks",
                0,
                1,
            ),
            (
                Code::Push(P::Unklar),
                "gate.push_unklar",
                "Push nicht sicher lesbar",
                0,
                1,
            ),
            (
                Code::Push(P::CommitNoVerify),
                "gate.commit_no_verify",
                "Commit ohne Hooks",
                0,
                1,
            ),
            (Code::Frist, "gate.frist", "Frist ueberschritten", 2, 1),
            (Code::Eingabe, "gate.eingabe", "Eingabe ungueltig", 2, 65),
            (
                Code::EingabeGross,
                "gate.eingabe_gross",
                "Eingabe zu gross",
                2,
                65,
            ),
            (Code::Regeln, "gate.regeln", "Regeln nicht lesbar", 2, 66),
            (Code::Intern, "gate.intern", "Interner Fehler", 2, 70),
        ];
        for (code, name, grund, copilot, wb) in zeilen {
            assert_eq!(code.name(), name);
            assert_eq!(code.grund(), grund);
            assert_eq!(code.rc_copilot(), copilot, "{name}");
            assert_eq!(code.rc_wb(), wb, "{name}");
        }
    }
}
