//! The world, the entry point `anwenden` and the shared checks (contract sections 2, 4 and 7).

use std::collections::{BTreeMap, BTreeSet};

use crate::daten::{
    Agent, AgentZustand, Akteur, Anlass, Frage, Handlung, Nachricht, RisikoAbnahme, Stand, Stufe,
    Ticket, Weckbedingung, WeltZustand, Wirkung,
};
use crate::fehler::{Ablehnung, Antwort, Code, nein};

/// The most characters of a title.
pub const TITEL_MAX: usize = 500;
/// The most characters of a goal, a result, a question, an answer or a message.
pub const TEXT_MAX: usize = 20_000;
/// The most characters of a remark, a reason or a review note.
pub const BEMERKUNG_MAX: usize = 2_000;
/// The most bytes of an identifier.
pub const KENNUNG_MAX: usize = 64;

/// Names no agent may carry, besides the identifier of the human.
const RESERVIERT: [&str; 3] = ["mensch", "system", "admin"];

/// True if `kennung` has the form of an identifier: 1 to 64 ASCII letters, digits, dot, underscore or hyphen,
/// starting with a letter or a digit.
#[must_use]
pub fn kennung_gueltig(kennung: &str) -> bool {
    let bytes = kennung.as_bytes();
    bytes.len() <= KENNUNG_MAX
        && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Refuses an identifier of the wrong form.
pub(crate) fn kennung_pruefen(kennung: &str, was: &str) -> Antwort<()> {
    if kennung_gueltig(kennung) {
        Ok(())
    } else {
        nein(
            Code::KennungUngueltig,
            format!("{was} hat nicht die Form einer Kennung"),
        )
    }
}

/// Refuses an empty text (`leer`) and a text longer than `max` characters.
pub(crate) fn text_pruefen(text: &str, max: usize, leer: Code, was: &str) -> Antwort<()> {
    if text.trim().is_empty() {
        return nein(leer, format!("{was} fehlt"));
    }
    if text.chars().count() > max {
        return nein(Code::ZuLang, format!("{was} ist laenger als {max} Zeichen"));
    }
    Ok(())
}

/// The state of one world. It changes only through [`Welt::anwenden`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welt {
    pub(crate) kennung: String,
    pub(crate) name: String,
    pub(crate) zustand: WeltZustand,
    pub(crate) mensch: String,
    pub(crate) hauptagent: String,
    pub(crate) agenten: BTreeMap<String, Agent>,
    pub(crate) tickets: BTreeMap<String, Ticket>,
    pub(crate) fragen: BTreeMap<String, Frage>,
    pub(crate) kanal: Vec<Nachricht>,
    pub(crate) direktchats: BTreeMap<(String, String), Vec<Nachricht>>,
    pub(crate) dod: Vec<String>,
    pub(crate) risiko_abnahme: RisikoAbnahme,
    pub(crate) letzte_nummer: u64,
}

impl Welt {
    /// A new running world with its human and its main agent.
    ///
    /// # Errors
    ///
    /// `kennung_ungueltig` if an identifier has the wrong form, the main agent carries a reserved name or the
    /// name of the human, or the name is empty.
    pub fn neu(
        kennung: &str,
        name: &str,
        mensch: &str,
        hauptagent: &str,
    ) -> Result<Self, Ablehnung> {
        kennung_pruefen(kennung, "Weltkennung")?;
        kennung_pruefen(mensch, "Kennung des Menschen")?;
        kennung_pruefen(hauptagent, "Kennung des Hauptagenten")?;
        text_pruefen(name, TITEL_MAX, Code::KennungUngueltig, "Weltname")?;
        if hauptagent == mensch || RESERVIERT.contains(&hauptagent) {
            return nein(
                Code::KennungUngueltig,
                "Der Hauptagent traegt einen reservierten Namen",
            );
        }
        let mut agenten = BTreeMap::new();
        agenten.insert(
            hauptagent.to_owned(),
            Agent {
                kennung: hauptagent.to_owned(),
                stufe: Stufe::Hauptagent,
                team: None,
                zustand: AgentZustand::Aktiv,
            },
        );
        Ok(Self {
            kennung: kennung.to_owned(),
            name: name.to_owned(),
            zustand: WeltZustand::Laeuft,
            mensch: mensch.to_owned(),
            hauptagent: hauptagent.to_owned(),
            agenten,
            tickets: BTreeMap::new(),
            fragen: BTreeMap::new(),
            kanal: Vec::new(),
            direktchats: BTreeMap::new(),
            dod: Vec::new(),
            risiko_abnahme: RisikoAbnahme::default(),
            letzte_nummer: 0,
        })
    }

    /// Applies one action and returns its effects. A refused action changes nothing.
    ///
    /// `erwartet` is the version the caller expects for the ticket the action names (0 for a ticket that does
    /// not exist yet). An action that names no ticket takes no expected version.
    ///
    /// # Errors
    ///
    /// An [`Ablehnung`] with a code from contract section 7.
    pub fn anwenden(
        &mut self,
        akteur: &Akteur,
        handlung: Handlung,
        erwartet: Option<u64>,
    ) -> Result<Vec<Wirkung>, Ablehnung> {
        self.akteur_pruefen(akteur)?;
        if let Some(version) = erwartet {
            self.version_pruefen(&handlung, version)?;
        }
        akteur_darf(akteur, &handlung)?;
        let mut neu = self.clone();
        let mut aus = Vec::new();
        neu.ausfuehren(akteur, handlung, &mut aus)?;
        *self = neu;
        Ok(aus)
    }

    /// The identifier of the world.
    #[must_use]
    pub fn kennung(&self) -> &str {
        &self.kennung
    }

    /// The name of the world.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The state of the world.
    #[must_use]
    pub fn zustand(&self) -> WeltZustand {
        self.zustand
    }

    /// The identifier of the human of the world.
    #[must_use]
    pub fn mensch(&self) -> &str {
        &self.mensch
    }

    /// The identifier of the main agent.
    #[must_use]
    pub fn hauptagent(&self) -> &str {
        &self.hauptagent
    }

    /// An agent by identifier.
    #[must_use]
    pub fn agent(&self, kennung: &str) -> Option<&Agent> {
        self.agenten.get(kennung)
    }

    /// All agents, sorted by identifier.
    pub fn agenten(&self) -> impl Iterator<Item = &Agent> {
        self.agenten.values()
    }

    /// A ticket by identifier.
    #[must_use]
    pub fn ticket(&self, kennung: &str) -> Option<&Ticket> {
        self.tickets.get(kennung)
    }

    /// All tickets, sorted by identifier.
    pub fn tickets(&self) -> impl Iterator<Item = &Ticket> {
        self.tickets.values()
    }

    /// A question by identifier.
    #[must_use]
    pub fn frage(&self, kennung: &str) -> Option<&Frage> {
        self.fragen.get(kennung)
    }

    /// All questions, sorted by identifier.
    pub fn fragen(&self) -> impl Iterator<Item = &Frage> {
        self.fragen.values()
    }

    /// All direct chats with their two participants in sorted order, sorted by that pair.
    pub fn direktchats(&self) -> impl Iterator<Item = (&str, &str, &[Nachricht])> {
        self.direktchats
            .iter()
            .map(|((a, b), nachrichten)| (a.as_str(), b.as_str(), nachrichten.as_slice()))
    }

    /// The messages of the channel.
    #[must_use]
    pub fn kanal(&self) -> &[Nachricht] {
        &self.kanal
    }

    /// The messages of the direct chat between `a` and `b`, in either order.
    #[must_use]
    pub fn direktchat(&self, a: &str, b: &str) -> &[Nachricht] {
        match self.direktchats.get(&paar(a, b)) {
            Some(nachrichten) => nachrichten,
            None => &[],
        }
    }

    /// The definition of done of the world.
    #[must_use]
    pub fn dod(&self) -> &[String] {
        &self.dod
    }

    /// Who approves a ticket with a risk.
    #[must_use]
    pub fn risiko_abnahme(&self) -> RisikoAbnahme {
        self.risiko_abnahme
    }

    /// The earliest wake time of a parked ticket, if any waits for a time (contract 5.5).
    #[must_use]
    pub fn naechste_weckzeit(&self) -> Option<u64> {
        self.tickets
            .values()
            .filter_map(|t| match t.parken.as_ref().map(|p| &p.bedingung) {
                Some(Weckbedingung::Zeit(zeit)) if t.stand == Stand::Wartet => Some(*zeit),
                _ => None,
            })
            .min()
    }

    fn ausfuehren(
        &mut self,
        a: &Akteur,
        handlung: Handlung,
        aus: &mut Vec<Wirkung>,
    ) -> Antwort<()> {
        match handlung {
            Handlung::Anlegen(neu) => self.anlegen(a, *neu, aus),
            Handlung::Annehmen {
                ticket,
                adressaten,
                team,
            } => self.annehmen(a, &ticket, adressaten, team, aus),
            Handlung::Uebernehmen { ticket } => self.uebernehmen(a, &ticket, aus),
            Handlung::Ergebnis {
                ticket,
                text,
                commit,
            } => self.ergebnis(a, &ticket, text, commit, aus),
            Handlung::Parken {
                ticket,
                grund,
                bedingung,
            } => self.parken(a, &ticket, grund, bedingung, aus),
            Handlung::Wecken { jetzt } => {
                self.wecken(jetzt, aus);
                Ok(())
            }
            Handlung::BrauchtDich { ticket, frage } => self.braucht_dich(a, &ticket, &frage, aus),
            Handlung::PruefungAnfordern { ticket, pruefer } => {
                self.pruefung_anfordern(a, &ticket, &pruefer, aus)
            }
            Handlung::Pruefnotiz {
                ticket,
                urteil,
                notiz,
            } => self.pruefnotiz(a, &ticket, urteil, notiz, aus),
            Handlung::Abnehmen {
                ticket,
                grund,
                bemerkung,
                dod_bestaetigt,
            } => self.abnehmen(a, &ticket, grund, bemerkung, dod_bestaetigt, aus),
            Handlung::Zurueckgeben { ticket, bemerkung } => {
                self.zurueckgeben(a, &ticket, &bemerkung, aus)
            }
            Handlung::WiederOeffnen { ticket, bemerkung } => {
                self.wieder_oeffnen(a, &ticket, &bemerkung, aus)
            }
            Handlung::Verwerfen { ticket, grund } => self.verwerfen(a, &ticket, &grund, aus),
            Handlung::Umadressieren {
                ticket,
                adressaten,
                team,
            } => self.umadressieren(a, &ticket, adressaten, team, aus),
            Handlung::RisikoSetzen { ticket, risiko } => {
                self.risiko_setzen(a, &ticket, risiko, aus)
            }
            Handlung::Unterbrechen { ticket } => self.unterbrechen(a, &ticket, aus),
            Handlung::Fortsetzen { ticket } => self.fortsetzen(a, &ticket, aus),
            Handlung::AgentAnlegen {
                kennung,
                stufe,
                team,
            } => self.agent_anlegen(a, kennung, stufe, team, aus),
            Handlung::AgentZustand { agent, zustand } => {
                self.agent_zustand(a, &agent, zustand, aus)
            }
            Handlung::WeltZustand { zustand } => self.welt_zustand(a, zustand, aus),
            Handlung::DodSetzen { punkte } => self.dod_setzen(a, punkte, aus),
            Handlung::RisikoAbnahmeSetzen { wert } => {
                // Only the admin comes here (akteur_darf, R-WELT-EINSTELLUNG).
                self.risiko_abnahme = wert;
                aus.push(Wirkung::Verlauf {
                    ticket: None,
                    art: "risiko-abnahme",
                    akteur: a.clone(),
                });
                Ok(())
            }
            Handlung::FrageStellen { kennung, text } => self.frage_stellen(a, kennung, text, aus),
            Handlung::FrageBeantworten { frage, antwort } => {
                self.frage_beantworten(a, &frage, antwort, aus)
            }
            Handlung::FrageZuruecknehmen { frage } => self.frage_zuruecknehmen(a, &frage, aus),
            Handlung::Senden { ziel, text } => self.senden(a, ziel, text, aus),
        }
    }

    /// R-WELT-ROLLE: the actor exists in the world; its stage comes from the record, never from the call.
    fn akteur_pruefen(&self, a: &Akteur) -> Antwort<()> {
        let bekannt = match a {
            Akteur::Mensch(k) => *k == self.mensch,
            Akteur::Agent(k) => self.agenten.contains_key(k),
            Akteur::Admin(k) => kennung_gueltig(k),
            Akteur::System => true,
        };
        if bekannt {
            Ok(())
        } else {
            nein(
                Code::UnbekannterAkteur,
                format!("Akteur '{}' ist in dieser Welt unbekannt", a.kennung()),
            )
        }
    }

    fn version_pruefen(&self, handlung: &Handlung, erwartet: u64) -> Antwort<()> {
        let Some(kennung) = handlung.ticket() else {
            return nein(
                Code::VersionKonflikt,
                "Die Handlung nennt kein Ticket; eine Version passt nicht",
            );
        };
        let ist = self.tickets.get(kennung).map_or(0, |t| t.version);
        if ist == erwartet {
            Ok(())
        } else {
            nein(
                Code::VersionKonflikt,
                format!("Ticket {kennung} hat Version {ist}, erwartet {erwartet}"),
            )
        }
    }

    pub(crate) fn ticket_holen(&self, kennung: &str) -> Antwort<Ticket> {
        match self.tickets.get(kennung) {
            Some(t) => Ok(t.clone()),
            None => nein(
                Code::TicketUnbekannt,
                format!("Ticket {kennung} gibt es nicht"),
            ),
        }
    }

    pub(crate) fn agent_holen(&self, kennung: &str) -> Antwort<&Agent> {
        match self.agenten.get(kennung) {
            Some(agent) => Ok(agent),
            None => nein(
                Code::AgentUnbekannt,
                format!("Agent {kennung} gibt es nicht"),
            ),
        }
    }

    /// Stores a changed ticket and counts its version up.
    pub(crate) fn speichern(&mut self, mut ticket: Ticket) {
        ticket.version += 1;
        self.tickets.insert(ticket.kennung.clone(), ticket);
    }

    /// The stage of an agent actor; none for every other actor.
    pub(crate) fn stufe(&self, a: &Akteur) -> Option<Stufe> {
        match a {
            Akteur::Agent(k) => self.agenten.get(k).map(|agent| agent.stufe),
            _ => None,
        }
    }

    pub(crate) fn ist_hauptagent(&self, a: &Akteur) -> bool {
        self.stufe(a) == Some(Stufe::Hauptagent)
    }

    /// The main agent, or the leader of the team named on the ticket.
    pub(crate) fn ist_fuehrung(&self, a: &Akteur, t: &Ticket) -> bool {
        if self.ist_hauptagent(a) {
            return true;
        }
        let Akteur::Agent(k) = a else {
            return false;
        };
        self.agenten.get(k).is_some_and(|agent| {
            agent.stufe == Stufe::Teamleiter && agent.team.is_some() && agent.team == t.team
        })
    }

    /// R-WELT-ABNAHME: the human or the leadership, never the assignee and never the author of the result.
    pub(crate) fn ist_abnehmer(&self, a: &Akteur, t: &Ticket) -> bool {
        let fuehrt = matches!(a, Akteur::Mensch(_)) || self.ist_fuehrung(a, t);
        let eigene_arbeit = t.bearbeiter.as_deref().is_some_and(|b| a.ist_agent(b))
            || t.ergebnis.as_ref().is_some_and(|e| e.verfasser == *a);
        fuehrt && !eigene_arbeit
    }

    /// Who gets the ticket: the return target if set, else the addressees and the agents of the team.
    pub(crate) fn empfaenger(&self, t: &Ticket) -> Vec<String> {
        if let Some(ziel) = &t.rueckgabe_an {
            return ziel.clone();
        }
        let mut alle: BTreeSet<String> = t.adressaten.iter().cloned().collect();
        if let Some(team) = &t.team {
            for agent in self.agenten.values() {
                if agent.team.as_ref() == Some(team) {
                    alle.insert(agent.kennung.clone());
                }
            }
        }
        alle.into_iter().collect()
    }

    /// Delivers the ticket to its recipients; a ticket without recipients (triage) goes to the main agent.
    pub(crate) fn zustellen(&self, t: &Ticket, anlass: Anlass, aus: &mut Vec<Wirkung>) {
        let mut ziele = self.empfaenger(t);
        if ziele.is_empty() {
            ziele.push(self.hauptagent.clone());
        }
        for empfaenger in ziele {
            aus.push(Wirkung::Zustellen {
                empfaenger,
                ticket: t.kennung.clone(),
                anlass,
            });
        }
    }

    pub(crate) fn adressaten_pruefen(
        &self,
        adressaten: &[String],
        team: Option<&str>,
    ) -> Antwort<()> {
        if adressaten.is_empty() && team.is_none() {
            return nein(
                Code::NichtAdressiert,
                "Das Ticket braucht Adressaten oder ein Team",
            );
        }
        for k in adressaten {
            self.agent_holen(k)?;
        }
        if let Some(team) = team {
            kennung_pruefen(team, "Team")?;
        }
        Ok(())
    }

    /// True if `kennung` may name a new agent: right form, not reserved, not the human, not taken.
    pub(crate) fn agentenname_pruefen(&self, kennung: &str) -> Antwort<()> {
        kennung_pruefen(kennung, "Agentenkennung")?;
        if kennung == self.mensch || RESERVIERT.contains(&kennung) {
            return nein(Code::KennungUngueltig, format!("{kennung} ist reserviert"));
        }
        if self.agenten.contains_key(kennung) {
            return nein(
                Code::KennungBelegt,
                format!("Agent {kennung} gibt es schon"),
            );
        }
        Ok(())
    }
}

/// R-WELT-SYSTEM and the admin rule: the carrier wakes and interrupts, the admin sets the risk setting, and
/// nobody else does either.
fn akteur_darf(a: &Akteur, handlung: &Handlung) -> Antwort<()> {
    let erlaubt = match a {
        Akteur::System => matches!(
            handlung,
            Handlung::Wecken { .. } | Handlung::Unterbrechen { .. }
        ),
        Akteur::Admin(_) => matches!(handlung, Handlung::RisikoAbnahmeSetzen { .. }),
        Akteur::Mensch(_) | Akteur::Agent(_) => !matches!(
            handlung,
            Handlung::Wecken { .. } | Handlung::RisikoAbnahmeSetzen { .. }
        ),
    };
    if erlaubt {
        Ok(())
    } else {
        nein(
            Code::NichtBerechtigt,
            format!("{} darf diese Handlung nicht", a.kennung()),
        )
    }
}

/// The key of a direct chat: the two identifiers in sorted order.
pub(crate) fn paar(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_owned(), b.to_owned())
    } else {
        (b.to_owned(), a.to_owned())
    }
}
