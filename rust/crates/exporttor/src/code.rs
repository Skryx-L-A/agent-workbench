//! The fixed codes `et.…`, their reason texts and exit codes (contract, section 6.4). The texts are fixed ASCII; no code
//! carries a value of the input.

/// One code of the gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The call is not one of the six forms.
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
    /// The hook `pre-receive`: the push replaces commits of a branch or a tag on the server (no fast-forward, contract 13.8).
    KeinVorspulen,
    /// The hook `pre-receive`: the push creates a branch `release/…` while the server already has one (contract 13.8).
    ReleaseOffen,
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
    /// The hook `pre-receive`: a Jira smart command in a new commit message without its own approval (contract 13.8).
    JiraBefehl,
    /// The hook file is missing (start check).
    HookFehlt,
    /// The hook folder is writable for the agent (start check).
    HookordnerSchreibbar,
    /// `core.hooksPath` does not point to the hook folder (start check).
    HookpfadFalsch,
    /// A name `pre-push` or `pre-commit` without extension next to the programs of the hook folder (Windows, contract 13.4).
    HookOhneEndung,
    /// `core.hooksPath` of the git calls of the gate cannot name a place without hooks: under Windows the program git is no file
    /// or something stands below it (contract 13.3, „Kein Hookordner unter Windows“).
    Hookleer,
    /// The program git of the git calls of the gate has a version below 2.45 or a version of a form the gate does not know
    /// (contract 13.3, „Festes Netz jedes git-Aufrufs“).
    GitFassung,
    /// The program git of the git calls of the gate is a 2.54: it runs hooks of the configuration and has no switch that turns
    /// them off for an event (contract 13.3, „Festes Netz jedes git-Aufrufs“).
    GitFassungHooks,
    /// Under Windows the empty file of the hook folder that `GIT_CONFIG_GLOBAL` of the git calls of the gate names is not read,
    /// is no plain file or is not empty (contract 13.3, „Festes Netz jedes git-Aufrufs“).
    GitKonfig,
    /// The hook: the target is no target repository, and hook.json does not allow foreign targets.
    ZielNichtEingetragen,
    /// The hook and the command `push`: the pushed ref lies below `refs/agenten/`, the work of an agent as the host fetched it,
    /// and no approval is given.
    AgentenRef,
    /// The acceptance of a draft by an agent or an unmeasured caller.
    AbnahmeAgent,
    /// An internal error, also a panic.
    Intern,
    /// The command `push`: its caller is the account of the agent (contract 13.6).
    MenschFehlt,
    /// The command `push`: fetching from the target or the push itself failed (contract 13.6).
    PushGescheitert,
    /// The command `einrichtung-umstellen`: no work tree of a repository (contract 13.7).
    UmstellungLage,
    /// The command `einrichtung-umstellen`: a setting or a submodule locks the repository; nothing changed.
    UmstellungGesperrt,
    /// The command `einrichtung-umstellen`: writing the `config` or a right failed; a second call completes it.
    UmstellungGescheitert,
    /// The command `einrichtung-umstellen`: `core.sharedRepository` gives a group its rights; nothing changed.
    UmstellungGeteilt,
}

/// Every code, in the order of the table of the contract (section 6.4).
pub const ALLE_CODES: [Code; 42] = [
    Code::Aufruf,
    Code::Eingabe,
    Code::EingabeGross,
    Code::VorgabeUngueltig,
    Code::PflichtenUngueltig,
    Code::ProjektUnbekannt,
    Code::ZweigGesperrt,
    Code::FreigabeUngueltig,
    Code::FreigabeVerbraucht,
    Code::KeinVorspulen,
    Code::ReleaseOffen,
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
    Code::JiraBefehl,
    Code::HookFehlt,
    Code::HookordnerSchreibbar,
    Code::HookpfadFalsch,
    Code::HookOhneEndung,
    Code::Hookleer,
    Code::GitFassung,
    Code::GitFassungHooks,
    Code::GitKonfig,
    Code::ZielNichtEingetragen,
    Code::AgentenRef,
    Code::AbnahmeAgent,
    Code::Intern,
    Code::MenschFehlt,
    Code::PushGescheitert,
    Code::UmstellungLage,
    Code::UmstellungGesperrt,
    Code::UmstellungGescheitert,
    Code::UmstellungGeteilt,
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
            Self::KeinVorspulen => "et.kein_vorspulen",
            Self::ReleaseOffen => "et.release_offen",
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
            Self::JiraBefehl => "et.jira_befehl",
            Self::HookFehlt => "et.hook_fehlt",
            Self::HookordnerSchreibbar => "et.hookordner_schreibbar",
            Self::HookpfadFalsch => "et.hookpfad_falsch",
            Self::HookOhneEndung => "et.hook_ohne_endung",
            Self::Hookleer => "et.hookleer",
            Self::GitFassung => "et.git_fassung",
            Self::GitFassungHooks => "et.git_fassung_hooks",
            Self::GitKonfig => "et.git_konfig",
            Self::ZielNichtEingetragen => "et.ziel_nicht_eingetragen",
            Self::AgentenRef => "et.agentenref",
            Self::AbnahmeAgent => "et.abnahme_agent",
            Self::Intern => "et.intern",
            Self::MenschFehlt => "et.mensch_fehlt",
            Self::PushGescheitert => "et.push_gescheitert",
            Self::UmstellungLage => "et.umstellung_lage",
            Self::UmstellungGesperrt => "et.umstellung_gesperrt",
            Self::UmstellungGescheitert => "et.umstellung_gescheitert",
            Self::UmstellungGeteilt => "et.umstellung_geteilt",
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
            Self::KeinVorspulen => "Push ersetzt Commits am Server, kein Vorspulen",
            Self::ReleaseOffen => "Ein Release-Zweig besteht schon am Server",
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
            Self::JiraBefehl => "Jira-Befehl in einer Commit-Nachricht, eigene Freigabe noetig",
            Self::HookFehlt => "Hook fehlt",
            Self::HookordnerSchreibbar => "Hookordner schreibbar",
            Self::HookpfadFalsch => "core.hooksPath falsch",
            Self::HookOhneEndung => {
                "pre-push oder pre-commit ohne Endung im Hookordner, entfernen oder einrichtung-umstellen neu ausfuehren"
            }
            Self::Hookleer => "Kein Hookpfad ohne Hooks fuer git",
            Self::GitFassung => "git des Hosts zu alt oder unlesbar",
            Self::GitFassungHooks => "git 2.54 sperrt keine Hooks aus der Konfiguration",
            Self::GitKonfig => "Leere Konfigurationsdatei fuer git fehlt oder ist nicht leer",
            Self::ZielNichtEingetragen => "Ziel nicht eingetragen",
            Self::AgentenRef => {
                "Arbeit eines Agenten, erst in einen eigenen Zweig uebernehmen oder Freigabe noetig"
            }
            Self::AbnahmeAgent => "Abnahme nur durch einen Menschen",
            Self::Intern => "Interner Fehler",
            Self::MenschFehlt => "Kein Mensch am Befehl",
            Self::PushGescheitert => "Push gescheitert",
            Self::UmstellungLage => "Repo nicht umstellbar",
            Self::UmstellungGesperrt => "Einstellung oder Untermodul im Repo gesperrt",
            Self::UmstellungGescheitert => "Umstellung gescheitert",
            Self::UmstellungGeteilt => "Repo fuer eine Gruppe geteilt",
        }
    }

    /// The exit code of the program for this code.
    #[must_use]
    pub fn rc(self) -> u8 {
        match self {
            Self::Aufruf => 64,
            Self::Eingabe | Self::EingabeGross => 65,
            Self::VorgabeUngueltig | Self::PflichtenUngueltig => 66,
            Self::UmstellungGesperrt => 69,
            Self::Intern => 70,
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLE: [(Code, &str, &str, u8); 42] = [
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
            Code::KeinVorspulen,
            "et.kein_vorspulen",
            "Push ersetzt Commits am Server, kein Vorspulen",
            1,
        ),
        (
            Code::ReleaseOffen,
            "et.release_offen",
            "Ein Release-Zweig besteht schon am Server",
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
        (
            Code::JiraBefehl,
            "et.jira_befehl",
            "Jira-Befehl in einer Commit-Nachricht, eigene Freigabe noetig",
            1,
        ),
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
            Code::HookOhneEndung,
            "et.hook_ohne_endung",
            "pre-push oder pre-commit ohne Endung im Hookordner, entfernen oder einrichtung-umstellen neu ausfuehren",
            1,
        ),
        (
            Code::Hookleer,
            "et.hookleer",
            "Kein Hookpfad ohne Hooks fuer git",
            1,
        ),
        (
            Code::GitFassung,
            "et.git_fassung",
            "git des Hosts zu alt oder unlesbar",
            1,
        ),
        (
            Code::GitFassungHooks,
            "et.git_fassung_hooks",
            "git 2.54 sperrt keine Hooks aus der Konfiguration",
            1,
        ),
        (
            Code::GitKonfig,
            "et.git_konfig",
            "Leere Konfigurationsdatei fuer git fehlt oder ist nicht leer",
            1,
        ),
        (
            Code::ZielNichtEingetragen,
            "et.ziel_nicht_eingetragen",
            "Ziel nicht eingetragen",
            1,
        ),
        (
            Code::AgentenRef,
            "et.agentenref",
            "Arbeit eines Agenten, erst in einen eigenen Zweig uebernehmen oder Freigabe noetig",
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
        (
            Code::UmstellungLage,
            "et.umstellung_lage",
            "Repo nicht umstellbar",
            1,
        ),
        (
            Code::UmstellungGesperrt,
            "et.umstellung_gesperrt",
            "Einstellung oder Untermodul im Repo gesperrt",
            69,
        ),
        (
            Code::UmstellungGescheitert,
            "et.umstellung_gescheitert",
            "Umstellung gescheitert",
            1,
        ),
        (
            Code::UmstellungGeteilt,
            "et.umstellung_geteilt",
            "Repo fuer eine Gruppe geteilt",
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
