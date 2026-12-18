//! The types of the gate: the request, the context and the situation that go in, and the answer that comes out.
//!
//! Nothing here reads a file or a JSON text. The caller builds the values from what it measured (contract, section 3) and
//! reads the answer (section 6).

/// A JSON value of a field that is there, as far as the gate cares: `null`, a text, or anything else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Roh {
    /// The value is `null`.
    Null,
    /// The value is a text.
    Text(String),
    /// The value is neither `null` nor a text (a number, a flag, a list, an object).
    Andere,
}

impl Roh {
    /// The value as the gate reads the class or the customer of an existing note: `null` is none, a text is the text, and
    /// any other value is the empty text. The empty text is never a key (contract 4), so such a class is no class and such a
    /// customer is a customer that has no entry.
    #[must_use]
    pub fn als_text(&self) -> Option<&str> {
        match self {
            Self::Null => None,
            Self::Text(t) => Some(t.as_str()),
            Self::Andere => Some(""),
        }
    }
}

/// The fields of a request as the writer sent them (contract, section 3.1). `None` means the field is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Felder {
    /// `art`: `anlegen`, `aendern` or `umklassieren`.
    pub art: Option<Roh>,
    /// `ziel`: the path of the note, relative to the root of the knowledge store.
    pub ziel: Option<Roh>,
    /// `inhalt`: the new text.
    pub inhalt: Option<Roh>,
    /// `vorher_sha256`: the hash of the note the writer saw.
    pub vorher_sha256: Option<Roh>,
    /// `klasse`: `auto` or a key of a class.
    pub klasse: Option<Roh>,
    /// `kunde`: a key of a customer, or `null`.
    pub kunde: Option<Roh>,
    /// `grund`: the reason of a person for lowering a class.
    pub grund: Option<Roh>,
}

/// A request of the writer. The form check is the gate's rule S1, so a request can be wrong in any way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Anfrage {
    /// The request is no object, or it has a field that is not one of the seven.
    Fremd,
    /// The request is an object with the fields that are there.
    Felder(Felder),
}

/// Who writes, measured by the calling program and never taken from the request (contract, section 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    /// A model: agent, worker, orchestrator or any other.
    Modell,
    /// A person on the way over the own program of the knowledge store.
    Mensch,
}

/// The tool a write is, as the gate computes it and as the caller asks the decision point for it (contract, section 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Werkzeug {
    /// `brain_schreiben`: every write that does not lower a class.
    Schreiben,
    /// `brain_senken`: a write that lowers a class.
    Senken,
}

impl Werkzeug {
    /// The name of the tool.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Schreiben => "brain_schreiben",
            Self::Senken => "brain_senken",
        }
    }
}

/// What the decision point answered and what the caller takes over into the second call (contract, section 3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freigabe {
    /// The class of the bound result.
    pub klasse: String,
    /// The customer of the bound result.
    pub kunde: Option<String>,
    /// The tool the decision point named.
    pub werkzeug: Werkzeug,
    /// True if another person than the writer had to approve.
    pub zweite_person: bool,
}

/// The context of a call, set by the calling program (contract, section 3.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kontext {
    /// Who writes.
    pub herkunft: Herkunft,
    /// The session of a model; `None` for a person.
    pub sitzung: Option<String>,
    /// The route of the session of a model; `None` for a person.
    pub route: Option<String>,
    /// `None` at the first call, at the second the answer of the decision point.
    pub freigabe: Option<Freigabe>,
    /// The pseudonym of the person who writes or, for a model, who told it to in the chat.
    pub person: Option<String>,
    /// The pseudonym of the person who approved; `None` without an approval.
    pub entscheidend: Option<String>,
}

/// The note at the target as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bestand {
    /// The hash of the whole file.
    pub sha256: String,
    /// `datenklasse` of the front matter, raw.
    pub klasse: Roh,
    /// `kunde` of the front matter, raw.
    pub kunde: Roh,
}

/// The target of the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ziel {
    /// Nothing lies at the path.
    Neu,
    /// A note lies at the path.
    Vorhanden(Bestand),
}

/// What the recognition found in the content (it can only raise).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Erkannt {
    /// The class the recognition found.
    pub klasse: Option<String>,
    /// The customers the recognition found.
    pub kunden: Vec<String>,
}

/// The inheritance of the session (contract `klassenerbe`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Erbe {
    /// No inheritance is given. This is the case of a person. For a model it is no valid state, and the gate then
    /// answers like for [`Erbe::Unklar`].
    Keins,
    /// The inheritance cannot be told.
    Unklar,
    /// The class and the customers of the sources.
    Wert {
        /// The class of the sources.
        klasse: Option<String>,
        /// The customers of the sources.
        kunden: Vec<String>,
    },
}

/// The situation at the moment of the request, read by the caller (contract, section 3.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lage {
    /// The note at the target.
    pub ziel: Ziel,
    /// The class of the place of the target, if a place has one.
    pub ort: Option<String>,
    /// The marks of the new note.
    pub kennzeichen: Vec<String>,
    /// The recognition over the content.
    pub erkannt: Erkannt,
    /// The inheritance of the session.
    pub erbe: Erbe,
}

/// Whether a person who writes has the class of the place chosen for them in advance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vorbelegung {
    /// The class is chosen automatically unless the person picks one.
    #[default]
    Auto,
    /// The person must pick a class.
    Keine,
}

/// A rule of the admins: a folder and an optional mark raise the class (contract, section 7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regel {
    /// The key of the rule.
    pub schluessel: String,
    /// The folder, relative to the root of the knowledge store, without a slash at the start or the end.
    pub ordner: String,
    /// The mark the new note must carry; `None` means any note under the folder.
    pub kennzeichen: Option<String>,
    /// The class the rule demands at least.
    pub klasse: String,
}

/// The block `schreiben` of the settings (contract, section 7). The default is the block that is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schreiben {
    /// What a person who writes has chosen in advance.
    pub vorbelegung_mensch: Vorbelegung,
    /// The rules of the admins.
    pub regeln: Vec<Regel>,
}

/// What the gate says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ergebnis {
    /// The caller may write now.
    Schreiben,
    /// The caller asks the decision point for the tool named in the answer and calls the gate a second time.
    FreigabeNoetig,
    /// The write is refused; the reason is in the answer.
    Abgelehnt,
}

impl Ergebnis {
    /// The word of the answer.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Schreiben => "schreiben",
            Self::FreigabeNoetig => "freigabe-noetig",
            Self::Abgelehnt => "abgelehnt",
        }
    }
}

/// The reason of a refusal, one for every code of the rules S1 to S18.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ablehnung {
    /// S1: the request breaks the form.
    AnfrageUngueltig,
    /// S2: no target.
    ZielFehlt,
    /// S3: the target breaks the form.
    ZielUngueltig,
    /// S4: a model without a route.
    RouteFehlt,
    /// S4: the route is not in the settings or has no class.
    RouteOhneKlasse,
    /// S5: a model names a class or a customer.
    KlasseNurMensch,
    /// S6: a person must pick a class and did not.
    KlasseWahlFehlt,
    /// S7: the picked class is not in `klassen`.
    KlasseUnbekannt,
    /// S7: the picked customer is not in `kunden`.
    KundeUnbekannt,
    /// S8: the route of the model may not read the note at the target.
    ZielGesperrt,
    /// S9: `anlegen` over a note.
    ZielVorhanden,
    /// S9: `aendern` or `umklassieren` without a note.
    ZielNichtVorhanden,
    /// S10: the hash is not the one of the note.
    StandAbweichend,
    /// S11: the class is to be computed, and the note has no valid class.
    BestandOhneKlasse,
    /// S17: lowering without a reason.
    GrundFehlt,
    /// S12: the inheritance cannot be told.
    ErbeUnklar,
    /// S13: more than one customer.
    KundenGemischt,
    /// S15: class or customer differ from the bound result.
    ErgebnisAbweichend,
    /// S15: the tool of the approval is not the tool of the request.
    WerkzeugAbweichend,
    /// S18: a second person is required and one of the two persons is missing.
    ZweitePersonFehlt,
    /// S18: a second person is required and both persons are the same.
    SelbePerson,
    /// S18: a person acts alone and the approving person is another.
    PersonAbweichend,
    /// S18: a model lowers and no person approved.
    EntscheidendFehlt,
}

impl Ablehnung {
    /// The code of the reason, as the contract writes it.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::AnfrageUngueltig => "anfrage-ungueltig",
            Self::ZielFehlt => "ziel-fehlt",
            Self::ZielUngueltig => "ziel-ungueltig",
            Self::RouteFehlt => "route-fehlt",
            Self::RouteOhneKlasse => "route-ohne-klasse",
            Self::KlasseNurMensch => "klasse-nur-mensch",
            Self::KlasseWahlFehlt => "klasse-wahl-fehlt",
            Self::KlasseUnbekannt => "klasse-unbekannt",
            Self::KundeUnbekannt => "kunde-unbekannt",
            Self::ZielGesperrt => "ziel-gesperrt",
            Self::ZielVorhanden => "ziel-vorhanden",
            Self::ZielNichtVorhanden => "ziel-nicht-vorhanden",
            Self::StandAbweichend => "stand-abweichend",
            Self::BestandOhneKlasse => "bestand-ohne-klasse",
            Self::GrundFehlt => "grund-fehlt",
            Self::ErbeUnklar => "erbe-unklar",
            Self::KundenGemischt => "kunden-gemischt",
            Self::ErgebnisAbweichend => "ergebnis-abweichend",
            Self::WerkzeugAbweichend => "werkzeug-abweichend",
            Self::ZweitePersonFehlt => "zweite-person-fehlt",
            Self::SelbePerson => "selbe-person",
            Self::PersonAbweichend => "person-abweichend",
            Self::EntscheidendFehlt => "entscheidend-fehlt",
        }
    }
}

/// The answer of the gate (contract, section 6): always the same six facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antwort {
    /// What the gate says.
    pub ergebnis: Ergebnis,
    /// The reason of a refusal; `None` otherwise.
    pub grund: Option<Ablehnung>,
    /// The value for `datenklasse` of the note; `None` at a refusal.
    pub klasse: Option<String>,
    /// The value for `kunde` of the note; `None` at a refusal or when the note has no customer.
    pub kunde: Option<String>,
    /// The effective class of the note before the write; `None` if there was none, and at a refusal.
    pub klasse_alt: Option<String>,
    /// The tool to ask the decision point for; set only with [`Ergebnis::FreigabeNoetig`].
    pub werkzeug: Option<Werkzeug>,
}

impl Antwort {
    /// A refusal with the reason.
    #[must_use]
    pub fn abgelehnt(grund: Ablehnung) -> Self {
        Self {
            ergebnis: Ergebnis::Abgelehnt,
            grund: Some(grund),
            klasse: None,
            kunde: None,
            klasse_alt: None,
            werkzeug: None,
        }
    }
}
