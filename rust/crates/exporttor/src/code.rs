//! The fixed codes `et.…`, their reason texts and exit codes (contract, section 6.4). The texts are fixed ASCII; no code
//! carries a value of the input.

/// One code of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The call is not one of the four forms.
    Aufruf,
    /// The input is not a valid input (section 6.2).
    Eingabe,
    /// The input is larger than 64 MiB.
    EingabeGross,
    /// The options are missing or invalid.
    VorgabeUngueltig,
    /// The duty file is missing or invalid while the gate is on.
    PflichtenUngueltig,
    /// A push without a project while target repositories are listed.
    ProjektUnbekannt,
    /// The branch is locked and no approval is given.
    ZweigGesperrt,
    /// The approval does not fit hash, target or branch.
    FreigabeUngueltig,
    /// The approval is used up.
    FreigabeVerbraucht,
    /// The branch name is outside the branch model of the project.
    ZweigModell,
    /// A new commit does not start with the ticket key.
    TicketFehlt,
    /// An agent file in the push.
    Agentendatei,
    /// An entry of the block list was found.
    Sperrliste,
    /// A secret was found.
    Geheimnis,
    /// A key path was found.
    Schluesselpfad,
    /// A question or remark to a person.
    FrageAnPerson,
    /// The marking of AI content for the customer is missing.
    KennzeichnungFehlt,
    /// A draft that no human has accepted.
    Entwurf,
    /// The hook, stage 17: the working folder of the session is open; no human has accepted it as a whole.
    EntwurfOffen,
    /// A commit identity that the company list does not allow.
    Identitaet,
    /// A forbidden trailer in a commit message.
    Trailer,
    /// The hook file is missing (start check).
    HookFehlt,
    /// The hook folder is writable for the agent (start check).
    HookordnerSchreibbar,
    /// `core.hooksPath` does not point to the hook folder (start check).
    HookpfadFalsch,
    /// The hook: the target is no target repository, and hook.json does not allow foreign targets.
    ZielNichtEingetragen,
    /// The acceptance of a draft by an agent or an unmeasured caller.
    AbnahmeAgent,
    /// An internal error, also a panic.
    Intern,
    /// The command `push`: its caller is the account of the agent (contract 13.6).
    MenschFehlt,
    /// The command `push`: fetching from the target or the push itself failed (contract 13.6).
    PushGescheitert,
}

/// Every code, in the order of the table of the contract (section 6.4).
pub const ALLE_CODES: [Code; 29] = [
    Code::Aufruf,
    Code::Eingabe,
    Code::EingabeGross,
    Code::VorgabeUngueltig,
    Code::PflichtenUngueltig,
    Code::ProjektUnbekannt,
    Code::ZweigGesperrt,
    Code::FreigabeUngueltig,
    Code::FreigabeVerbraucht,
    Code::ZweigModell,
    Code::TicketFehlt,
    Code::Agentendatei,
    Code::Sperrliste,
    Code::Geheimnis,
    Code::Schluesselpfad,
    Code::FrageAnPerson,
    Code::KennzeichnungFehlt,
    Code::Entwurf,
    Code::EntwurfOffen,
    Code::Identitaet,
    Code::Trailer,
    Code::HookFehlt,
    Code::HookordnerSchreibbar,
    Code::HookpfadFalsch,
    Code::ZielNichtEingetragen,
    Code::AbnahmeAgent,
    Code::Intern,
    Code::MenschFehlt,
    Code::PushGescheitert,
];

impl Code {
    /// The code as text, for example `et.sperrliste`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Aufruf => "et.aufruf",
            Self::Eingabe => "et.eingabe",
            Self::EingabeGross => "et.eingabe_gross",
            Self::VorgabeUngueltig => "et.vorgabe_ungueltig",
            Self::PflichtenUngueltig => "et.pflichten_ungueltig",
            Self::ProjektUnbekannt => "et.projekt_unbekannt",
            Self::ZweigGesperrt => "et.zweig_gesperrt",
            Self::FreigabeUngueltig => "et.freigabe_ungueltig",
            Self::FreigabeVerbraucht => "et.freigabe_verbraucht",
            Self::ZweigModell => "et.zweig_modell",
            Self::TicketFehlt => "et.ticket_fehlt",
            Self::Agentendatei => "et.agentendatei",
            Self::Sperrliste => "et.sperrliste",
            Self::Geheimnis => "et.geheimnis",
            Self::Schluesselpfad => "et.schluesselpfad",
            Self::FrageAnPerson => "et.frage_an_person",
            Self::KennzeichnungFehlt => "et.kennzeichnung_fehlt",
            Self::Entwurf => "et.entwurf",
            Self::EntwurfOffen => "et.entwurf_offen",
            Self::Identitaet => "et.identitaet",
            Self::Trailer => "et.trailer",
            Self::HookFehlt => "et.hook_fehlt",
            Self::HookordnerSchreibbar => "et.hookordner_schreibbar",
            Self::HookpfadFalsch => "et.hookpfad_falsch",
            Self::ZielNichtEingetragen => "et.ziel_nicht_eingetragen",
            Self::AbnahmeAgent => "et.abnahme_agent",
            Self::Intern => "et.intern",
            Self::MenschFehlt => "et.mensch_fehlt",
            Self::PushGescheitert => "et.push_gescheitert",
        }
    }

    /// The fixed reason text (ASCII). `et.aufruf` has none: it goes to stderr only.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::Aufruf => "",
            Self::Eingabe => "Eingabe ungueltig",
            Self::EingabeGross => "Eingabe zu gross",
            Self::VorgabeUngueltig => "Optionen ungueltig",
            Self::PflichtenUngueltig => "Pflichtendatei fehlt oder ungueltig",
            Self::ProjektUnbekannt => "Projekt des Repos unbekannt",
            Self::ZweigGesperrt => "Zweig gesperrt, Freigabe noetig",
            Self::FreigabeUngueltig => "Freigabe passt nicht",
            Self::FreigabeVerbraucht => "Freigabe schon verbraucht",
            Self::ZweigModell => "Zweigname ausserhalb des Branchmodells",
            Self::TicketFehlt => "Ticket-Schluessel fehlt",
            Self::Agentendatei => "Agenten-Datei im Push",
            Self::Sperrliste => "Eintrag der Sperrliste gefunden",
            Self::Geheimnis => "Geheimnis gefunden",
            Self::Schluesselpfad => "Schluesselpfad gefunden",
            Self::FrageAnPerson => "Frage oder Anmerkung an eine Person",
            Self::KennzeichnungFehlt => "KI-Kennzeichnung fehlt",
            Self::Entwurf => "Entwurf nicht abgenommen",
            Self::EntwurfOffen => "Entwurf offen, Arbeitsordner nicht abgenommen",
            Self::Identitaet => "Commit-Identitaet nicht erlaubt",
            Self::Trailer => "Trailer verboten",
            Self::HookFehlt => "Hook fehlt",
            Self::HookordnerSchreibbar => "Hookordner schreibbar",
            Self::HookpfadFalsch => "core.hooksPath falsch",
            Self::ZielNichtEingetragen => "Ziel nicht eingetragen",
            Self::AbnahmeAgent => "Abnahme nur durch einen Menschen",
            Self::Intern => "Interner Fehler",
            Self::MenschFehlt => "Kein Mensch am Befehl",
            Self::PushGescheitert => "Push gescheitert",
        }
    }

    /// The exit code of the program for this code.
    #[must_use]
    pub fn rc(self) -> u8 {
        match self {
            Self::Aufruf => 64,
            Self::Eingabe | Self::EingabeGross => 65,
            Self::VorgabeUngueltig | Self::PflichtenUngueltig => 66,
            Self::Intern => 70,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLE: [(Code, &str, &str, u8); 29] = [
        (Code::Aufruf, "et.aufruf", "", 64),
        (Code::Eingabe, "et.eingabe", "Eingabe ungueltig", 65),
        (
            Code::EingabeGross,
            "et.eingabe_gross",
            "Eingabe zu gross",
            65,
        ),
        (
            Code::VorgabeUngueltig,
            "et.vorgabe_ungueltig",
            "Optionen ungueltig",
            66,
        ),
        (
            Code::PflichtenUngueltig,
            "et.pflichten_ungueltig",
            "Pflichtendatei fehlt oder ungueltig",
            66,
        ),
        (
            Code::ProjektUnbekannt,
            "et.projekt_unbekannt",
            "Projekt des Repos unbekannt",
            1,
        ),
        (
            Code::ZweigGesperrt,
            "et.zweig_gesperrt",
            "Zweig gesperrt, Freigabe noetig",
            1,
        ),
        (
            Code::FreigabeUngueltig,
            "et.freigabe_ungueltig",
            "Freigabe passt nicht",
            1,
        ),
        (
            Code::FreigabeVerbraucht,
            "et.freigabe_verbraucht",
            "Freigabe schon verbraucht",
            1,
        ),
        (
            Code::ZweigModell,
            "et.zweig_modell",
            "Zweigname ausserhalb des Branchmodells",
            1,
        ),
        (
            Code::TicketFehlt,
            "et.ticket_fehlt",
            "Ticket-Schluessel fehlt",
            1,
        ),
        (
            Code::Agentendatei,
            "et.agentendatei",
            "Agenten-Datei im Push",
            1,
        ),
        (
            Code::Sperrliste,
            "et.sperrliste",
            "Eintrag der Sperrliste gefunden",
            1,
        ),
        (Code::Geheimnis, "et.geheimnis", "Geheimnis gefunden", 1),
        (
            Code::Schluesselpfad,
            "et.schluesselpfad",
            "Schluesselpfad gefunden",
            1,
        ),
        (
            Code::FrageAnPerson,
            "et.frage_an_person",
            "Frage oder Anmerkung an eine Person",
            1,
        ),
        (
            Code::KennzeichnungFehlt,
            "et.kennzeichnung_fehlt",
            "KI-Kennzeichnung fehlt",
            1,
        ),
        (Code::Entwurf, "et.entwurf", "Entwurf nicht abgenommen", 1),
        (
            Code::EntwurfOffen,
            "et.entwurf_offen",
            "Entwurf offen, Arbeitsordner nicht abgenommen",
            1,
        ),
        (
            Code::Identitaet,
            "et.identitaet",
            "Commit-Identitaet nicht erlaubt",
            1,
        ),
        (Code::Trailer, "et.trailer", "Trailer verboten", 1),
        (Code::HookFehlt, "et.hook_fehlt", "Hook fehlt", 1),
        (
            Code::HookordnerSchreibbar,
            "et.hookordner_schreibbar",
            "Hookordner schreibbar",
            1,
        ),
        (
            Code::HookpfadFalsch,
            "et.hookpfad_falsch",
            "core.hooksPath falsch",
            1,
        ),
        (
            Code::ZielNichtEingetragen,
            "et.ziel_nicht_eingetragen",
            "Ziel nicht eingetragen",
            1,
        ),
        (
            Code::AbnahmeAgent,
            "et.abnahme_agent",
            "Abnahme nur durch einen Menschen",
            1,
        ),
        (Code::Intern, "et.intern", "Interner Fehler", 70),
        (
            Code::MenschFehlt,
            "et.mensch_fehlt",
            "Kein Mensch am Befehl",
            1,
        ),
        (
            Code::PushGescheitert,
            "et.push_gescheitert",
            "Push gescheitert",
            1,
        ),
    ];

    #[test]
    fn text_grund_und_rc_nach_der_tabelle() {
        for (code, text, grund, rc) in ALLE {
            assert_eq!(code.text(), text);
            assert_eq!(code.grund(), grund, "{text}");
            assert_eq!(code.rc(), rc, "{text}");
            assert!(code.grund().is_ascii() && text.is_ascii(), "{text}");
        }
    }

    #[test]
    fn die_liste_der_codes_ist_die_tabelle() {
        let codes: Vec<Code> = ALLE.iter().map(|(c, ..)| *c).collect();
        assert_eq!(codes, ALLE_CODES.to_vec());
    }
}
