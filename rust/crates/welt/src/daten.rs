//! The data model of a world (contract section 2), the actions (section 3) and the effects (section 8).

use std::collections::BTreeSet;

/// Who performs an action (contract 2.1). The service measures the origin; the core trusts it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Akteur {
    /// The measured human of the world.
    Mensch(String),
    /// A measured human in the operator role. Sets settings of the world, nothing else.
    Admin(String),
    /// An agent registered in the world.
    Agent(String),
    /// The agent carrier itself. Wakes and interrupts, nothing else.
    System,
}

impl Akteur {
    /// The identifier of the actor; `system` for the carrier.
    #[must_use]
    pub fn kennung(&self) -> &str {
        match self {
            Self::Mensch(k) | Self::Admin(k) | Self::Agent(k) => k.as_str(),
            Self::System => "system",
        }
    }

    /// True if the actor is the agent with this identifier.
    #[must_use]
    pub fn ist_agent(&self, kennung: &str) -> bool {
        matches!(self, Self::Agent(k) if k == kennung)
    }
}

/// The stage of an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stufe {
    /// The one main agent of the world.
    Hauptagent,
    /// The leader of a team.
    Teamleiter,
    /// A member of a team or of no team.
    Mitglied,
}

/// The state of an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentZustand {
    /// Takes tickets.
    Aktiv,
    /// Takes no new ticket.
    Pausiert,
    /// Stopped; its running tickets are interrupted.
    Gestoppt,
    /// Archived; its running tickets are interrupted.
    Archiviert,
}

/// The state of a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeltZustand {
    /// Tickets are taken.
    Laeuft,
    /// No ticket is taken.
    Pausiert,
    /// No ticket is taken; running tickets are interrupted.
    Gestoppt,
}

/// The kind of a ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// A project; parent of stories.
    Vorhaben,
    /// A story; child of a project, parent of tasks.
    Story,
    /// A task; child of a story, parent of subtasks.
    Task,
    /// A subtask; child of a task.
    Subtask,
    /// An order without hierarchy (the default).
    Auftrag,
    /// A defect.
    Fehler,
    /// A piece of research.
    Recherche,
    /// A review.
    Pruefung,
    /// A proposal for a skill.
    SkillVorschlag,
}

impl Art {
    /// True if a ticket of this kind may be the parent of a ticket of kind `kind`.
    #[must_use]
    pub fn traegt(self, kind: Self) -> bool {
        matches!(
            (self, kind),
            (Self::Vorhaben, Self::Story) | (Self::Story, Self::Task) | (Self::Task, Self::Subtask)
        )
    }
}

/// The state of a ticket (contract 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// Not yet addressed; the main agent decides.
    Triage,
    /// Addressed and free to take.
    Offen,
    /// Taken by its assignee.
    Laeuft,
    /// Parked by its assignee until a time or another ticket.
    Wartet,
    /// Waits for the answer to a question.
    BrauchtDich,
    /// Has a result and waits for approval.
    ZurAbnahme,
    /// A reviewer checks the result.
    InPruefung,
    /// Approved.
    Abgenommen,
    /// Handed back for a new version.
    Zurueckgegeben,
    /// Discarded for good.
    Verworfen,
    /// Interrupted by a stop.
    Unterbrochen,
}

impl Stand {
    /// All states, in the order of the contract.
    pub const ALLE: [Self; 11] = [
        Self::Triage,
        Self::Offen,
        Self::Laeuft,
        Self::Wartet,
        Self::BrauchtDich,
        Self::ZurAbnahme,
        Self::InPruefung,
        Self::Abgenommen,
        Self::Zurueckgegeben,
        Self::Verworfen,
        Self::Unterbrochen,
    ];

    /// The name of the state as the contract writes it.
    #[must_use]
    pub fn als_text(self) -> &'static str {
        match self {
            Self::Triage => "triage",
            Self::Offen => "offen",
            Self::Laeuft => "laeuft",
            Self::Wartet => "wartet",
            Self::BrauchtDich => "braucht_dich",
            Self::ZurAbnahme => "zur_abnahme",
            Self::InPruefung => "in_pruefung",
            Self::Abgenommen => "abgenommen",
            Self::Zurueckgegeben => "zurueckgegeben",
            Self::Verworfen => "verworfen",
            Self::Unterbrochen => "unterbrochen",
        }
    }
}

/// A risk value of a ticket. A ticket with a risk is approved only under rule `R-WELT-RISIKO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risiko {
    /// The ticket changes an interface.
    Schnittstelle,
    /// The ticket changes the structure of data.
    Datenaufbau,
    /// The ticket touches credentials.
    Zugangsdaten,
}

/// The verdict of a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urteil {
    /// The result passes.
    Bestanden,
    /// The result has defects.
    Maengel,
}

/// The reason of an approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbnahmeGrund {
    /// Done.
    Erledigt,
    /// Partly done; the rest becomes a ticket of its own.
    Teilweise,
}

/// In which role an approval was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbnahmeRolle {
    /// The human of the world.
    Mensch,
    /// The independent reviewer of a ticket with a risk.
    Pruefer,
    /// The main agent or the leader of the team.
    Fuehrung,
}

/// The setting that decides who approves a ticket with a risk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RisikoAbnahme {
    /// Only the human approves.
    Mensch,
    /// The independent reviewer with a verdict or the human approves (the default).
    #[default]
    PrueferOderMensch,
}

/// When a parked ticket wakes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Weckbedingung {
    /// At this time in seconds; the caller gives the time, the core has no clock.
    Zeit(u64),
    /// When this ticket is approved or discarded.
    Ticket(String),
}

/// A registered agent (contract 2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// The identifier.
    pub kennung: String,
    /// The stage.
    pub stufe: Stufe,
    /// The team, if any.
    pub team: Option<String>,
    /// The state.
    pub zustand: AgentZustand,
}

/// The result of a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ergebnis {
    /// The text of the result.
    pub text: String,
    /// The commit the result names, if any.
    pub commit: Option<String>,
    /// Who wrote the result: the assignee, or the carrier for a parent whose children are done.
    pub verfasser: Akteur,
    /// The version of the result, counted from 1.
    pub fassung: u32,
}

/// A requested review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pruefung {
    /// The reviewing agent.
    pub pruefer: String,
    /// The version of the result under review.
    pub fassung: u32,
    /// Who requested the review.
    pub angefordert_von: Akteur,
    /// The verdict, once given.
    pub urteil: Option<Urteil>,
    /// The note of the reviewer, once given.
    pub notiz: Option<String>,
}

/// An approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abnahme {
    /// Who approved.
    pub durch: Akteur,
    /// In which role.
    pub rolle: AbnahmeRolle,
    /// The reason.
    pub grund: AbnahmeGrund,
    /// The remark, if any.
    pub bemerkung: Option<String>,
    /// The version of the result that was approved.
    pub fassung: u32,
}

/// Why and until when a ticket is parked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parken {
    /// The reason.
    pub grund: String,
    /// The wake condition.
    pub bedingung: Weckbedingung,
}

/// A ticket (contract 2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// The identifier.
    pub kennung: String,
    /// The title.
    pub titel: String,
    /// The goal.
    pub ziel: String,
    /// The kind.
    pub art: Art,
    /// The state.
    pub stand: Stand,
    /// Who created the ticket.
    pub absender: Akteur,
    /// The agents the ticket is addressed to.
    pub adressaten: Vec<String>,
    /// The team the ticket is addressed to.
    pub team: Option<String>,
    /// The agent that took the ticket.
    pub bearbeiter: Option<String>,
    /// After a return, a wake or an answer: the only agents the ticket goes to.
    pub rueckgabe_an: Option<Vec<String>>,
    /// The parent ticket.
    pub eltern: Option<String>,
    /// Tickets that must be approved first.
    pub abhaengigkeiten: Vec<String>,
    /// The risk values; empty means normal.
    pub risiko: BTreeSet<Risiko>,
    /// The latest result.
    pub ergebnis: Option<Ergebnis>,
    /// The number of results written so far.
    pub fassung: u32,
    /// The review of the latest result.
    pub pruefung: Option<Pruefung>,
    /// The approval.
    pub abnahme: Option<Abnahme>,
    /// The approval before the last reopening.
    pub vorige_abnahme: Option<Abnahme>,
    /// The parking.
    pub parken: Option<Parken>,
    /// The open question the ticket waits for.
    pub frage: Option<String>,
    /// The approved ticket this one is the rest of.
    pub herkunft: Option<String>,
    /// The version; 1 after creation, plus 1 with each change.
    pub version: u64,
}

/// The state of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrageStand {
    /// Waits for the human.
    Offen,
    /// Answered by the human.
    Beantwortet,
    /// Withdrawn.
    Zurueckgenommen,
}

/// A question to the human (contract 2.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frage {
    /// The identifier.
    pub kennung: String,
    /// Who asked.
    pub von: Akteur,
    /// The text.
    pub text: String,
    /// The state.
    pub stand: FrageStand,
    /// The answer of the human.
    pub antwort: Option<String>,
}

/// Where a message goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ziel {
    /// The channel of the world; visible to all, wakes only the named recipients.
    Kanal(Vec<String>),
    /// The direct chat with this participant.
    Direkt(String),
}

/// A message in the channel or in a direct chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nachricht {
    /// The running number in the world, counted from 1.
    pub nummer: u64,
    /// The sender: always the actor of the action.
    pub von: Akteur,
    /// The text.
    pub text: String,
    /// The recipients.
    pub empfaenger: Vec<String>,
}

/// The fields of a new ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neu {
    /// The identifier; the caller chooses it, the core has no randomness.
    pub kennung: String,
    /// The title.
    pub titel: String,
    /// The goal.
    pub ziel: String,
    /// The kind.
    pub art: Art,
    /// The agents the ticket is addressed to; empty with no team means triage.
    pub adressaten: Vec<String>,
    /// The team the ticket is addressed to.
    pub team: Option<String>,
    /// The parent ticket.
    pub eltern: Option<String>,
    /// Tickets that must be approved first.
    pub abhaengigkeiten: Vec<String>,
    /// The risk values.
    pub risiko: BTreeSet<Risiko>,
}

/// An action on the world (contract 3.2 and 4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handlung {
    /// Create a ticket.
    Anlegen(Box<Neu>),
    /// Address a triage ticket.
    Annehmen {
        /// The ticket.
        ticket: String,
        /// The new addressees.
        adressaten: Vec<String>,
        /// The new team.
        team: Option<String>,
    },
    /// Take a ticket.
    Uebernehmen {
        /// The ticket.
        ticket: String,
    },
    /// Write the result.
    Ergebnis {
        /// The ticket.
        ticket: String,
        /// The text.
        text: String,
        /// The commit, if any.
        commit: Option<String>,
    },
    /// Park a running ticket.
    Parken {
        /// The ticket.
        ticket: String,
        /// The reason.
        grund: String,
        /// The wake condition.
        bedingung: Weckbedingung,
    },
    /// Wake every parked ticket whose time has come.
    Wecken {
        /// The current time in seconds.
        jetzt: u64,
    },
    /// Let a ticket wait for an open question.
    BrauchtDich {
        /// The ticket.
        ticket: String,
        /// The question.
        frage: String,
    },
    /// Request a review.
    PruefungAnfordern {
        /// The ticket.
        ticket: String,
        /// The reviewing agent.
        pruefer: String,
    },
    /// Give the verdict of a review.
    Pruefnotiz {
        /// The ticket.
        ticket: String,
        /// The verdict.
        urteil: Urteil,
        /// The note.
        notiz: String,
    },
    /// Approve a ticket.
    Abnehmen {
        /// The ticket.
        ticket: String,
        /// The reason.
        grund: AbnahmeGrund,
        /// The remark.
        bemerkung: Option<String>,
        /// The approver confirms the definition of done of the world.
        dod_bestaetigt: bool,
    },
    /// Hand a ticket back from approval.
    Zurueckgeben {
        /// The ticket.
        ticket: String,
        /// The remark.
        bemerkung: String,
    },
    /// Reopen an approved ticket.
    WiederOeffnen {
        /// The ticket.
        ticket: String,
        /// The remark.
        bemerkung: String,
    },
    /// Discard a ticket.
    Verwerfen {
        /// The ticket.
        ticket: String,
        /// The reason.
        grund: String,
    },
    /// Address a ticket anew.
    Umadressieren {
        /// The ticket.
        ticket: String,
        /// The new addressees.
        adressaten: Vec<String>,
        /// The new team.
        team: Option<String>,
    },
    /// Set the risk values of a ticket.
    RisikoSetzen {
        /// The ticket.
        ticket: String,
        /// The new risk values.
        risiko: BTreeSet<Risiko>,
    },
    /// Interrupt a ticket.
    Unterbrechen {
        /// The ticket.
        ticket: String,
    },
    /// Resume an interrupted ticket.
    Fortsetzen {
        /// The ticket.
        ticket: String,
    },
    /// Register an agent.
    AgentAnlegen {
        /// The identifier.
        kennung: String,
        /// The stage; never the main agent.
        stufe: Stufe,
        /// The team.
        team: Option<String>,
    },
    /// Set the state of an agent.
    AgentZustand {
        /// The agent.
        agent: String,
        /// The new state.
        zustand: AgentZustand,
    },
    /// Set the state of the world.
    WeltZustand {
        /// The new state.
        zustand: WeltZustand,
    },
    /// Set the definition of done of the world.
    DodSetzen {
        /// The points; empty removes it.
        punkte: Vec<String>,
    },
    /// Set who approves a ticket with a risk.
    RisikoAbnahmeSetzen {
        /// The new value.
        wert: RisikoAbnahme,
    },
    /// Ask the human a question.
    FrageStellen {
        /// The identifier.
        kennung: String,
        /// The text.
        text: String,
    },
    /// Answer a question.
    FrageBeantworten {
        /// The question.
        frage: String,
        /// The answer.
        antwort: String,
    },
    /// Withdraw a question.
    FrageZuruecknehmen {
        /// The question.
        frage: String,
    },
    /// Send a message.
    Senden {
        /// Where it goes.
        ziel: Ziel,
        /// The text.
        text: String,
    },
}

impl Handlung {
    /// The ticket the action names, if it names one.
    #[must_use]
    pub fn ticket(&self) -> Option<&str> {
        match self {
            Self::Anlegen(neu) => Some(neu.kennung.as_str()),
            Self::Annehmen { ticket, .. }
            | Self::Uebernehmen { ticket }
            | Self::Ergebnis { ticket, .. }
            | Self::Parken { ticket, .. }
            | Self::BrauchtDich { ticket, .. }
            | Self::PruefungAnfordern { ticket, .. }
            | Self::Pruefnotiz { ticket, .. }
            | Self::Abnehmen { ticket, .. }
            | Self::Zurueckgeben { ticket, .. }
            | Self::WiederOeffnen { ticket, .. }
            | Self::Verwerfen { ticket, .. }
            | Self::Umadressieren { ticket, .. }
            | Self::RisikoSetzen { ticket, .. }
            | Self::Unterbrechen { ticket }
            | Self::Fortsetzen { ticket } => Some(ticket.as_str()),
            Self::Wecken { .. }
            | Self::AgentAnlegen { .. }
            | Self::AgentZustand { .. }
            | Self::WeltZustand { .. }
            | Self::DodSetzen { .. }
            | Self::RisikoAbnahmeSetzen { .. }
            | Self::FrageStellen { .. }
            | Self::FrageBeantworten { .. }
            | Self::FrageZuruecknehmen { .. }
            | Self::Senden { .. } => None,
        }
    }
}

/// Why a ticket is delivered to an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anlass {
    /// A new ticket.
    Neu,
    /// A triage ticket was addressed.
    Angenommen,
    /// The ticket was handed back or reopened.
    Rueckgabe,
    /// The parked ticket woke.
    Geweckt,
    /// The question of the ticket was answered or withdrawn.
    Beantwortet,
    /// The ticket was addressed anew.
    Umadressiert,
    /// A review was requested.
    Pruefung,
    /// The verdict of the requested review is in.
    Geprueft,
    /// The interrupted ticket was resumed.
    Fortgesetzt,
    /// All dependencies of the ticket are approved now.
    Frei,
    /// All children of the parent are approved.
    KinderFertig,
}

/// An effect of an action (contract 8). The service carries it out; each delivery to an agent is a reason to wake it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wirkung {
    /// Deliver a ticket to an agent.
    Zustellen {
        /// The agent.
        empfaenger: String,
        /// The ticket.
        ticket: String,
        /// Why.
        anlass: Anlass,
    },
    /// Deliver a result to the sender of the ticket.
    Ergebnis {
        /// The sender of the ticket.
        empfaenger: Akteur,
        /// The ticket.
        ticket: String,
        /// The version of the result.
        fassung: u32,
    },
    /// Deliver a message.
    Nachricht {
        /// The recipient.
        empfaenger: String,
        /// The number of the message.
        nummer: u64,
    },
    /// Deliver a question to the human.
    Frage {
        /// The human.
        empfaenger: String,
        /// The question.
        frage: String,
    },
    /// Deliver the answer of a question to the agent who asked it.
    Antwort {
        /// The agent who asked.
        empfaenger: String,
        /// The question.
        frage: String,
    },
    /// Write an entry to the history.
    Verlauf {
        /// The ticket, or none for an event of the world.
        ticket: Option<String>,
        /// The kind of the event.
        art: &'static str,
        /// The actor.
        akteur: Akteur,
    },
}
