//! Refusals and their codes (contract section 7).

use std::error::Error;
use std::fmt;

/// The code of a refusal. The text form is the one of the contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// An identifier has the wrong form or is reserved.
    KennungUngueltig,
    /// The identifier is taken.
    KennungBelegt,
    /// The actor is neither the human nor an agent of the world.
    UnbekannterAkteur,
    /// The ticket does not exist.
    TicketUnbekannt,
    /// The agent does not exist.
    AgentUnbekannt,
    /// The question does not exist.
    FrageUnbekannt,
    /// The transition is not allowed from this state.
    FalscherStand,
    /// The actor may not perform this action.
    NichtBerechtigt,
    /// The world is paused or stopped.
    WeltSteht,
    /// The agent or the reviewer is not active.
    AgentNichtAktiv,
    /// The agent is neither addressee nor in the team nor the return target.
    NichtAdressiert,
    /// The agent already holds a running ticket.
    Besetzt,
    /// A dependency is not approved.
    AbhaengigkeitOffen,
    /// The reviewer is the assignee, the author, the requester or the sender.
    PrueferBefangen,
    /// The ticket with a risk is approved only by the human or the independent reviewer.
    RisikoNurMensch,
    /// A mandatory remark is empty.
    BemerkungFehlt,
    /// A mandatory text is empty.
    TextFehlt,
    /// A text is longer than its limit.
    ZuLang,
    /// The approval does not confirm the definition of done of the world.
    DodOffen,
    /// The expected version differs.
    VersionKonflikt,
    /// A wait or a parent forms a cycle.
    Zyklus,
    /// The parent chain is not allowed or the parent is final.
    ElternUngueltig,
    /// The question is answered or withdrawn.
    FrageNichtOffen,
}

impl Code {
    /// The code as the contract writes it.
    #[must_use]
    pub fn als_text(self) -> &'static str {
        match self {
            Self::KennungUngueltig => "kennung_ungueltig",
            Self::KennungBelegt => "kennung_belegt",
            Self::UnbekannterAkteur => "unbekannter_akteur",
            Self::TicketUnbekannt => "ticket_unbekannt",
            Self::AgentUnbekannt => "agent_unbekannt",
            Self::FrageUnbekannt => "frage_unbekannt",
            Self::FalscherStand => "falscher_stand",
            Self::NichtBerechtigt => "nicht_berechtigt",
            Self::WeltSteht => "welt_steht",
            Self::AgentNichtAktiv => "agent_nicht_aktiv",
            Self::NichtAdressiert => "nicht_adressiert",
            Self::Besetzt => "besetzt",
            Self::AbhaengigkeitOffen => "abhaengigkeit_offen",
            Self::PrueferBefangen => "pruefer_befangen",
            Self::RisikoNurMensch => "risiko_nur_mensch",
            Self::BemerkungFehlt => "bemerkung_fehlt",
            Self::TextFehlt => "text_fehlt",
            Self::ZuLang => "zu_lang",
            Self::DodOffen => "dod_offen",
            Self::VersionKonflikt => "version_konflikt",
            Self::Zyklus => "zyklus",
            Self::ElternUngueltig => "eltern_ungueltig",
            Self::FrageNichtOffen => "frage_nicht_offen",
        }
    }
}

/// A refused action. The world stays as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ablehnung {
    /// The code.
    pub code: Code,
    /// A text for people.
    pub text: String,
}

impl Ablehnung {
    pub(crate) fn neu(code: Code, text: impl Into<String>) -> Self {
        Self {
            code,
            text: text.into(),
        }
    }
}

impl fmt::Display for Ablehnung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.als_text(), self.text)
    }
}

impl Error for Ablehnung {}

/// The result of an internal step.
pub(crate) type Antwort<T> = Result<T, Ablehnung>;

/// A refusal as an error value.
pub(crate) fn nein<T>(code: Code, text: impl Into<String>) -> Antwort<T> {
    Err(Ablehnung::neu(code, text))
}
