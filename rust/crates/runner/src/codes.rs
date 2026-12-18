//! The codes of the runner that are not stages of the check of a message (contract `runner`, section 7, with the supplement of
//! 16.12.2026 for the codes of the program). The stages 1 to 9 name their codes in [`vergabe::empfang::RunnerCode`].

/// A code of the runner outside the check of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// `runner.zustand`: the state folder cannot be read or written.
    Zustand,
    /// `runner.protokoll`: the line of the chain cannot be written.
    Protokoll,
    /// `runner.dienst_weg`: the connection to the service ended, the session is no longer in the list.
    DienstWeg,
    /// `runner.dienst_fehlt`: the service is not connected.
    DienstFehlt,
    /// `runner.nicht_gekoppelt`: no coupling.
    NichtGekoppelt,
    /// `runner.plattform`: a system without a build, such as macOS.
    Plattform,
    /// `runner.konfiguration`: the configuration is missing, unsafe or out of form.
    Konfiguration,
    /// `runner.aufruf`: an unknown call or a missing argument.
    Aufruf,
    /// `runner.abschirmung`: the shield of the memory against core images failed.
    Abschirmung,
    /// `runner.server`: the assignment point cannot be reached or answers out of form.
    Server,
    /// `runner.kopplung_frist`: no human confirmed the coupling within 600 s.
    KopplungFrist,
    /// `runner.kopplung_abgelehnt`: the coupling was refused or the code was not valid.
    KopplungAbgelehnt,
    /// `runner.server_schluessel`: the key of the assignment point does not match the code of the coupling.
    ServerSchluessel,
    /// `runner.widerrufen`: the assignment point revoked the coupling.
    Widerrufen,
    /// `runner.bereits_gekoppelt`: `koppeln` with an existing coupling.
    BereitsGekoppelt,
    /// `runner.code_argument`: `koppeln --code`; the code comes on stdin only, so that it is in no command line and no history.
    CodeArgument,
    /// `runner.start_unklar`: `Starten` reached the service, but whether a session started is not known (no answer, or the
    /// state folder failed after `Gestartet`); the outcome `abgelehnt` with this code instead of `abgebrochen`.
    StartUnklar,
    /// `runner.antwort`: an answer of the assignment point without signature, with the signature of another key, or bound to
    /// another device or another request (contract vergabe, section 15); it has no effect.
    Antwort,
}

impl Code {
    /// The code, such as `runner.zustand`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Zustand => "runner.zustand",
            Self::Protokoll => "runner.protokoll",
            Self::DienstWeg => "runner.dienst_weg",
            Self::DienstFehlt => "runner.dienst_fehlt",
            Self::NichtGekoppelt => "runner.nicht_gekoppelt",
            Self::Plattform => "runner.plattform",
            Self::Konfiguration => "runner.konfiguration",
            Self::Aufruf => "runner.aufruf",
            Self::Abschirmung => "runner.abschirmung",
            Self::Server => "runner.server",
            Self::KopplungFrist => "runner.kopplung_frist",
            Self::KopplungAbgelehnt => "runner.kopplung_abgelehnt",
            Self::ServerSchluessel => "runner.server_schluessel",
            Self::Widerrufen => "runner.widerrufen",
            Self::BereitsGekoppelt => "runner.bereits_gekoppelt",
            Self::CodeArgument => "runner.code_argument",
            Self::StartUnklar => "runner.start_unklar",
            Self::Antwort => "runner.antwort",
        }
    }

    /// The fixed ASCII reason; it never names a path, a person or a content.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::Zustand => "state folder not usable",
            Self::Protokoll => "protocol line not writable",
            Self::DienstWeg => "connection to the service lost",
            Self::DienstFehlt => "service not connected",
            Self::NichtGekoppelt => "not coupled",
            Self::Plattform => "not available on this system",
            Self::Konfiguration => "configuration missing or unsafe",
            Self::Aufruf => "unknown call",
            Self::Abschirmung => "memory shield failed",
            Self::Server => "assignment point not reachable",
            Self::KopplungFrist => "no confirmation in time",
            Self::KopplungAbgelehnt => "coupling refused",
            Self::ServerSchluessel => "server key does not match the code",
            Self::Widerrufen => "coupling revoked",
            Self::BereitsGekoppelt => "already coupled",
            Self::CodeArgument => "no --code: give the code on stdin to wb-runner koppeln",
            Self::StartUnklar => "start at the service not confirmed",
            Self::Antwort => "answer without valid signature or binding",
        }
    }

    /// The exit code of the program (contract `runner`, section 3.1): 64 call, 69 not available, 74 input or output,
    /// 75 temporary, 77 refused, 78 configuration.
    #[must_use]
    pub fn exit(self) -> u8 {
        match self {
            Self::Aufruf | Self::BereitsGekoppelt | Self::CodeArgument => 64,
            Self::NichtGekoppelt | Self::Plattform | Self::Abschirmung => 69,
            Self::Zustand | Self::Protokoll => 74,
            Self::Server
            | Self::KopplungFrist
            | Self::DienstWeg
            | Self::DienstFehlt
            | Self::StartUnklar => 75,
            Self::KopplungAbgelehnt | Self::ServerSchluessel | Self::Widerrufen | Self::Antwort => {
                77
            }
            Self::Konfiguration => 78,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn every_code_has_the_prefix_and_an_ascii_reason() {
        let alle = [
            Code::Zustand,
            Code::Protokoll,
            Code::DienstWeg,
            Code::DienstFehlt,
            Code::NichtGekoppelt,
            Code::Plattform,
            Code::Konfiguration,
            Code::Aufruf,
            Code::Abschirmung,
            Code::Server,
            Code::KopplungFrist,
            Code::KopplungAbgelehnt,
            Code::ServerSchluessel,
            Code::Widerrufen,
            Code::BereitsGekoppelt,
            Code::CodeArgument,
            Code::StartUnklar,
            Code::Antwort,
        ];
        for c in alle {
            assert!(c.code().starts_with("runner."));
            assert!(c.grund().is_ascii());
            assert!(matches!(c.exit(), 64 | 69 | 74 | 75 | 77 | 78));
        }
        assert_eq!(Code::Plattform.exit(), 69);
        assert_eq!(Code::Widerrufen.exit(), 77);
        assert_eq!(Code::CodeArgument.exit(), 64);
        assert!(Code::CodeArgument.grund().contains("stdin"));
        assert_eq!(Code::Antwort.exit(), 77);
    }
}
