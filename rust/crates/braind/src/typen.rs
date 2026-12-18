//! The shared types of the contract `braind` (`rust/spec/braind/README.md`). Only an addendum of the contract changes this
//! file; the three parts of the build use the types and never change them.

use std::fmt;

/// The limits of section 2.2 of the contract.
pub mod grenzen {
    /// Bytes of the request line.
    pub const ZEILE: usize = 8_192;
    /// Bytes of the whole head.
    pub const KOPF: usize = 16_384;
    /// Fields of the head.
    pub const KOPF_FELDER: usize = 64;
    /// Bytes of a JSON body.
    pub const KOERPER_JSON: usize = 2_097_152;
    /// Bytes of an upload body.
    pub const KOERPER_HOCHLADEN: usize = 52_428_800;
    /// Bytes of the content of a note in UTF-8 (contract `schreibtor`, 3.1).
    pub const NOTIZ: usize = 1_048_576;
    /// Depth of JSON.
    pub const TIEFE: usize = 64;
    /// Seconds until the end of the head.
    pub const KOPF_S: u64 = 10;
    /// Seconds for a JSON body.
    pub const KOERPER_S: u64 = 30;
    /// Seconds for an upload body.
    pub const HOCHLADEN_S: u64 = 300;
    /// Connections at the same time.
    pub const VERBINDUNGEN: usize = 64;
    /// Requests per person per window.
    pub const RATE_PERSON: u32 = 120;
    /// Sign-ins per source address per window.
    pub const RATE_ANMELDEN: u32 = 30;
    /// Uploads per person per window.
    pub const RATE_HOCHLADEN: u32 = 10;
    /// Chat starts per person per window.
    pub const RATE_CHAT: u32 = 20;
    /// Seconds of the sliding window of every rate.
    pub const FENSTER_S: u64 = 60;
    /// Seconds of a whole chat.
    pub const CHAT_S: u64 = 600;
    /// Rounds of a chat.
    pub const CHAT_RUNDEN: u32 = 8;
    /// Messages of a chat request.
    pub const CHAT_NACHRICHTEN: usize = 100;
    /// Bytes of one message.
    pub const NACHRICHT: usize = 32_768;
    /// Largest number of hits.
    pub const K_MAX: u32 = 50;
    /// Number of hits without `k`.
    pub const K_VORGABE: u32 = 5;
    /// Bytes of the question `q`.
    pub const FRAGE: usize = 1_024;
    /// Seconds a proposal of the chat stays valid (section 8.4).
    pub const VORSCHLAG_S: u64 = 120;
    /// Seconds the room roles of a person stay valid (section 3.3).
    pub const ROLLEN_S: u64 = 60;
    /// Hours a session lives at most (section 3.1).
    pub const SITZUNG_H: u64 = 12;
    /// Minutes a session lives without a request (section 3.1).
    pub const SITZUNG_LEER_MIN: u64 = 60;
    /// The `k` of the reciprocal rank fusion across two customers (section 9).
    pub const RRF_K: u32 = 15;
}

/// Every error code of the contract (`$defs.fehlercode` of `braind.schema.json`), with its HTTP status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fehlercode {
    /// `braind.betrieb_aus`, 503.
    BetriebAus,
    /// `braind.zeile_zu_lang`, 414.
    ZeileZuLang,
    /// `braind.kopf_zu_gross`, 431.
    KopfZuGross,
    /// `braind.koerper_zu_gross`, 413.
    KoerperZuGross,
    /// `braind.zeit_ueberschritten`, 408.
    ZeitUeberschritten,
    /// `braind.ausgelastet`, 503.
    Ausgelastet,
    /// `braind.zu_viele`, 429.
    ZuViele,
    /// `braind.weg_unbekannt`, 404.
    WegUnbekannt,
    /// `braind.methode`, 405.
    Methode,
    /// `braind.anmeldung_fehlt`, 401.
    AnmeldungFehlt,
    /// `braind.anmeldung_abgelaufen`, 401.
    AnmeldungAbgelaufen,
    /// `braind.csrf`, 403.
    Csrf,
    /// `braind.zustand_unbekannt`, 400.
    ZustandUnbekannt,
    /// `braind.konto_form`, 403.
    KontoForm,
    /// `braind.forgejo_fehler`, 502.
    ForgejoFehler,
    /// `braind.forgejo_stumm`, 503.
    ForgejoStumm,
    /// `braind.stelle_stumm`, 503.
    StelleStumm,
    /// `braind.anfrage_ungueltig`, 400.
    AnfrageUngueltig,
    /// `braind.person_ohne_leseklasse`, 403.
    PersonOhneLeseklasse,
    /// `braind.nicht_gefunden`, 404; also for everything the person may not see (section 2.3).
    NichtGefunden,
    /// `braind.schreibrecht_fehlt`, 403.
    SchreibrechtFehlt,
    /// `braind.admin_fehlt`, 403.
    AdminFehlt,
    /// `braind.ziel_gesperrt`, 403.
    ZielGesperrt,
    /// `braind.ziel_vorhanden`, 409.
    ZielVorhanden,
    /// `braind.stand_veraltet`, 409.
    StandVeraltet,
    /// `braind.dateiart`, 415.
    Dateiart,
    /// `braind.tor_klasse_unbekannt`, 400.
    TorKlasseUnbekannt,
    /// `braind.tor_grund_fehlt`, 400.
    TorGrundFehlt,
    /// `braind.tor_abgelehnt`, 400: every other refusal of the write gate.
    TorAbgelehnt,
    /// `braind.route_unbekannt`, 404.
    RouteUnbekannt,
    /// `braind.route_ohne_klasse`, 503.
    RouteOhneKlasse,
    /// `braind.modellweg_stumm`, 503 (or the event `fehler` in a chat).
    ModellwegStumm,
    /// `braind.modell_fehler`, 502 (or the event `fehler` in a chat).
    ModellFehler,
    /// `braind.suche_stumm`, 503.
    SucheStumm,
    /// `braind.protokoll`, 503: the log line could not be written, nothing goes out.
    Protokoll,
    /// `braind.signatur`, 401.
    Signatur,
    /// `braind.intern`, 500; every part not built yet answers with it (fail closed).
    Intern,
}

impl Fehlercode {
    /// The code as it stands in the body `{"fehler": …}`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::BetriebAus => "braind.betrieb_aus",
            Self::ZeileZuLang => "braind.zeile_zu_lang",
            Self::KopfZuGross => "braind.kopf_zu_gross",
            Self::KoerperZuGross => "braind.koerper_zu_gross",
            Self::ZeitUeberschritten => "braind.zeit_ueberschritten",
            Self::Ausgelastet => "braind.ausgelastet",
            Self::ZuViele => "braind.zu_viele",
            Self::WegUnbekannt => "braind.weg_unbekannt",
            Self::Methode => "braind.methode",
            Self::AnmeldungFehlt => "braind.anmeldung_fehlt",
            Self::AnmeldungAbgelaufen => "braind.anmeldung_abgelaufen",
            Self::Csrf => "braind.csrf",
            Self::ZustandUnbekannt => "braind.zustand_unbekannt",
            Self::KontoForm => "braind.konto_form",
            Self::ForgejoFehler => "braind.forgejo_fehler",
            Self::ForgejoStumm => "braind.forgejo_stumm",
            Self::StelleStumm => "braind.stelle_stumm",
            Self::AnfrageUngueltig => "braind.anfrage_ungueltig",
            Self::PersonOhneLeseklasse => "braind.person_ohne_leseklasse",
            Self::NichtGefunden => "braind.nicht_gefunden",
            Self::SchreibrechtFehlt => "braind.schreibrecht_fehlt",
            Self::AdminFehlt => "braind.admin_fehlt",
            Self::ZielGesperrt => "braind.ziel_gesperrt",
            Self::ZielVorhanden => "braind.ziel_vorhanden",
            Self::StandVeraltet => "braind.stand_veraltet",
            Self::Dateiart => "braind.dateiart",
            Self::TorKlasseUnbekannt => "braind.tor_klasse_unbekannt",
            Self::TorGrundFehlt => "braind.tor_grund_fehlt",
            Self::TorAbgelehnt => "braind.tor_abgelehnt",
            Self::RouteUnbekannt => "braind.route_unbekannt",
            Self::RouteOhneKlasse => "braind.route_ohne_klasse",
            Self::ModellwegStumm => "braind.modellweg_stumm",
            Self::ModellFehler => "braind.modell_fehler",
            Self::SucheStumm => "braind.suche_stumm",
            Self::Protokoll => "braind.protokoll",
            Self::Signatur => "braind.signatur",
            Self::Intern => "braind.intern",
        }
    }

    /// The HTTP status of the code.
    #[must_use]
    pub fn status(self) -> u16 {
        match self {
            Self::ZustandUnbekannt
            | Self::AnfrageUngueltig
            | Self::TorKlasseUnbekannt
            | Self::TorGrundFehlt
            | Self::TorAbgelehnt => 400,
            Self::AnmeldungFehlt | Self::AnmeldungAbgelaufen | Self::Signatur => 401,
            Self::Csrf
            | Self::KontoForm
            | Self::PersonOhneLeseklasse
            | Self::SchreibrechtFehlt
            | Self::AdminFehlt
            | Self::ZielGesperrt => 403,
            Self::WegUnbekannt | Self::NichtGefunden | Self::RouteUnbekannt => 404,
            Self::Methode => 405,
            Self::ZeitUeberschritten => 408,
            Self::ZielVorhanden | Self::StandVeraltet => 409,
            Self::KoerperZuGross => 413,
            Self::ZeileZuLang => 414,
            Self::Dateiart => 415,
            Self::ZuViele => 429,
            Self::KopfZuGross => 431,
            Self::Intern => 500,
            Self::ForgejoFehler | Self::ModellFehler => 502,
            Self::BetriebAus
            | Self::Ausgelastet
            | Self::ForgejoStumm
            | Self::StelleStumm
            | Self::RouteOhneKlasse
            | Self::ModellwegStumm
            | Self::SucheStumm
            | Self::Protokoll => 503,
        }
    }
}

impl fmt::Display for Fehlercode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for Fehlercode {}

/// The operating switch of section 5.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Betrieb {
    /// `werkbank`: the service runs.
    Werkbank,
    /// `angebunden`: the service runs, the search has a foreign source behind the search process.
    Angebunden,
    /// `aus`: every route answers `braind.betrieb_aus`.
    Aus,
}

impl Betrieb {
    /// Reads the value fail closed: a missing or unknown value is [`Betrieb::Aus`].
    #[must_use]
    pub fn lesen(wert: Option<&str>) -> Self {
        match wert {
            Some("werkbank") => Self::Werkbank,
            Some("angebunden") => Self::Angebunden,
            _ => Self::Aus,
        }
    }

    /// Whether any route may run.
    #[must_use]
    pub fn laeuft(self) -> bool {
        !matches!(self, Self::Aus)
    }
}

/// The option `hinweis_gesperrt` of section 4.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hinweis {
    /// `zahl` (default): the number of blocked hits.
    Zahl,
    /// `nie_kundendaten`: the number without units of a customer.
    NieKundendaten,
    /// `aus`: no number.
    Aus,
}

/// The routes of section 6, by their key in the log line (column "Weg").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weg {
    /// `GET /gesund`; writes no line.
    Gesund,
    /// `GET /anmelden` and the callback.
    Anmelden,
    /// `POST /abmelden`.
    Abmelden,
    /// `POST /ereignis/forgejo`.
    Ereignis,
    /// `GET /ich`.
    Ich,
    /// `GET /raeume`.
    Raeume,
    /// `GET /suche`.
    Suche,
    /// `GET /notiz/<raum>/<pfad>`.
    NotizLesen,
    /// `GET /datei/<raum>/<pfad>`.
    DateiLesen,
    /// `POST /notiz/<raum>`.
    NotizAnlegen,
    /// `PUT /notiz/<raum>/<pfad>`.
    NotizAendern,
    /// `POST /klasse/<raum>/<pfad>`.
    KlasseSetzen,
    /// `PUT /datei/<raum>/<pfad>`.
    Hochladen,
    /// `GET /freigabe/<kennung>`.
    FreigabeStand,
    /// `POST /freigabe/<kennung>/einloesen`.
    FreigabeEinloesen,
    /// `GET /chat/routen`.
    ChatRouten,
    /// `POST /chat`.
    Chat,
    /// `POST /chat/vorschlag/<kennung>/bestaetigen`.
    VorschlagBestaetigen,
    /// `POST /chat/vorschlag/<kennung>/verwerfen`.
    VorschlagVerwerfen,
    /// `GET /diagnose`.
    Diagnose,
    /// A path no route knows.
    Unbekannt,
}

impl Weg {
    /// The key of the route in the field `weg` of the line `braind.zugriff`.
    #[must_use]
    pub fn schluessel(self) -> &'static str {
        match self {
            Self::Gesund => "gesund",
            Self::Anmelden => "anmelden",
            Self::Abmelden => "abmelden",
            Self::Ereignis => "ereignis",
            Self::Ich => "ich",
            Self::Raeume => "raeume",
            Self::Suche => "suche",
            Self::NotizLesen => "notiz.lesen",
            Self::DateiLesen => "datei.lesen",
            Self::NotizAnlegen => "notiz.anlegen",
            Self::NotizAendern => "notiz.aendern",
            Self::KlasseSetzen => "klasse.setzen",
            Self::Hochladen => "hochladen",
            Self::FreigabeStand => "freigabe.stand",
            Self::FreigabeEinloesen => "freigabe.einloesen",
            Self::ChatRouten => "chat.routen",
            Self::Chat => "chat",
            Self::VorschlagBestaetigen => "vorschlag.bestaetigen",
            Self::VorschlagVerwerfen => "vorschlag.verwerfen",
            Self::Diagnose => "diagnose",
            Self::Unbekannt => "unbekannt",
        }
    }
}

/// A secret that never shows in `Debug`, a log line or an answer (the token of a person, section 3.1).
#[derive(Clone, PartialEq, Eq)]
pub struct Geheim(String);

impl Geheim {
    /// Wraps a secret.
    #[must_use]
    pub fn neu(wert: String) -> Self {
        Self(wert)
    }

    /// The secret, for the one call that needs it.
    #[must_use]
    pub fn offen(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Geheim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Geheim(…)")
    }
}

/// What makes the person of a request (section 3.2). Nothing of it comes from the request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonSicht {
    /// The key of the person from the sign-in name (section 3.1).
    pub kennung: String,
    /// The pseudonym from the decision point, `ps_` and 32 lower hex digits.
    pub pseudonym: String,
    /// The groups of the company settings that name the pseudonym.
    pub gruppen: Vec<String>,
    /// Whether the list `admins` of the company default made the person an admin at the login. Only a record: the routes
    /// ask the current list on each request, so a removal holds at once.
    pub admin: bool,
}

/// The data of a session: the person and the token, only in memory (section 3.1).
#[derive(Clone, Debug)]
pub struct Sitzungsdaten {
    /// The person.
    pub person: PersonSicht,
    /// The access token of the person at Forgejo.
    pub token: Geheim,
    /// The refresh token of the person at Forgejo.
    pub auffrischen: Geheim,
}

/// The role of a person in a room (section 3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rolle {
    /// `pull` is exactly `true`.
    Lesen,
    /// `push` is exactly `true`.
    Schreiben,
    /// `admin` is exactly `true`.
    Admin,
}

/// A value of the front matter as read (contract 4, "Suche mit Tor", step 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Feldwert {
    /// The field is missing or `null`.
    Fehlt,
    /// The field is a text.
    Text(String),
    /// The field is there and no text.
    KeinText,
}

/// A unit as the rights see it: room, path, and the raw class and customer of its front matter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einheit {
    /// The room (a repository in Forgejo).
    pub raum: String,
    /// The path of the note in the room.
    pub pfad: String,
    /// The field `datenklasse`.
    pub klasse: Feldwert,
    /// The field `kunde`.
    pub kunde: Feldwert,
}

/// Where an output goes, for the rule R (section 4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Weise {
    /// To the person in the browser, without a model: `lesen_person` (P7).
    Lesen,
    /// Into the context of a model in a chat: `darf_person` with the route, the floor of the cloud and the customer room.
    Chat {
        /// The route of the chat.
        route: String,
        /// The customer of the conversation, or `None`.
        kunde: Option<String>,
    },
}

/// The verdict of the rule R for one output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urteil {
    /// R1, R2 and R3 allow it.
    Frei,
    /// R1 allows it, R2 or R3 blocks it: it counts as blocked (section 4.3).
    Gesperrt,
    /// R1 blocks it, or it belongs to another customer room: it does not exist for the person and never counts.
    Unsichtbar,
}

/// A reference to another unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verweis {
    /// The room.
    pub raum: String,
    /// The path.
    pub pfad: String,
}

/// A note as read through Forgejo with the token of the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notiz {
    /// The unit.
    pub einheit: Einheit,
    /// The raw bytes of the note.
    pub roh: Vec<u8>,
    /// The text without front matter.
    pub inhalt: String,
    /// The field `status`, `aktiv` when missing.
    pub status: String,
    /// The successors from the front matter, unfiltered.
    pub abgeloest_durch: Vec<Verweis>,
}

/// A question to the search (section 6.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frage {
    /// The question `q`.
    pub q: String,
    /// The number of hits.
    pub k: u32,
    /// The rooms of the request; empty means every room with a role.
    pub raeume: Vec<String>,
}

/// One hit as it goes to the browser (section 6.3), already filtered by R.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Treffer {
    /// The room.
    pub raum: String,
    /// The path.
    pub pfad: String,
    /// The title.
    pub titel: String,
    /// The excerpt.
    pub auszug: String,
    /// The class from the front matter, the `vorgabestufe` when missing.
    pub klasse: String,
    /// The customer, or `None`.
    pub kunde: Option<String>,
    /// The status.
    pub status: String,
    /// The successors that R allows; empty means the field is left out.
    pub abgeloest_durch: Vec<Verweis>,
}

/// The answer of the search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuchAntwort {
    /// The hits.
    pub treffer: Vec<Treffer>,
    /// The number of hits R2 or R3 blocked among the first `k`, regardless of `hinweis_gesperrt`.
    pub gesperrt: u32,
    /// The number of those that belong to a customer (for `nie_kundendaten`).
    pub gesperrt_kunde: u32,
    /// Whether a search process answered with `fallback: true`.
    pub rueckfall: bool,
    /// The blocked hits among the first `k`, grouped for the lines `ausgabe.gesperrt`; the sum of `anzahl` is `gesperrt`.
    pub sperren: Vec<Sperre>,
    /// The state of the LLM-Sortierung (section 9, addendum 18.12.2026); `None` when the option is off.
    pub sortierung: Option<Sortierstand>,
}

/// The state of the LLM-Sortierung of one search (contract `braind`, section 9, addendum 18.12.2026): the field `sortierung` of
/// the answer, present only when the option is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sortierstand {
    /// Whether the order of the route holds for the candidates it saw.
    pub sortiert: bool,
    /// Why the route saw nothing or why its answer did not count; with `sortiert: true` only [`Sortiergrund::TorRoute`].
    pub grund: Option<Sortiergrund>,
}

/// The reason of a search without LLM-Sortierung, or of candidates that kept their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sortiergrund {
    /// A candidate belongs to a customer or has the highest class, or the chat has a customer: no call.
    TorKunde,
    /// A candidate is not free for the route; it keeps its place and the route never sees it.
    TorRoute,
    /// Fewer than two candidates for the route: nothing to order.
    ZuWenige,
    /// The route has no model path, or it is no longer in the registry.
    RouteFehlt,
    /// Too many calls of the route are still open.
    Belegt,
    /// The route did not answer within the deadline.
    Frist,
    /// The model path or the target answered with an error.
    Fehler,
    /// The answer is no order of exactly the candidates: a foreign or a doubled number, a missing candidate, other text.
    AntwortUngueltig,
}

impl Sortiergrund {
    /// The code in the field `grund`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::TorKunde => "tor_kunde",
            Self::TorRoute => "tor_route",
            Self::ZuWenige => "zu_wenige",
            Self::RouteFehlt => "route_fehlt",
            Self::Belegt => "belegt",
            Self::Frist => "frist",
            Self::Fehler => "fehler",
            Self::AntwortUngueltig => "antwort_ungueltig",
        }
    }
}

/// A group of blocked outputs with the same reason, class and customer: one line `ausgabe.gesperrt` (contract 5, section 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sperre {
    /// The number of blocked outputs of the group, at least 1.
    pub anzahl: u32,
    /// The code with which R blocked (`darf`, contract 3), `einheit-ohne-klasse` for a class that is no text.
    pub grund: String,
    /// The effective class of the units; `None` for the reason `einheit-ohne-klasse`.
    pub klasse: Option<String>,
    /// The customer of the units, or `None`.
    pub kunde: Option<String>,
}

/// The state of one stage of the search, for the diagnosis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stufenstand {
    /// The class of the stage, with the customer after a colon for customer stages.
    pub stufe: String,
    /// Whether the process answers.
    pub erreichbar: bool,
    /// The answers with `fallback: true` since the start (A125).
    pub rueckfall: u64,
}

/// The kind of a write (contract `schreibtor`, 3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schreibart {
    /// `anlegen`.
    Anlegen,
    /// `aendern`.
    Aendern,
    /// `umklassieren`.
    Umklassieren,
}

/// The field `kunde` of a write (section 6.4): not given, `null` or a customer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Kundenwahl {
    /// The field is missing; the gate decides.
    #[default]
    Offen,
    /// `null`: explicitly no customer.
    Keiner,
    /// The key of a customer.
    Kunde(String),
}

impl Kundenwahl {
    /// Whether the request carries the field at all (`null` included).
    #[must_use]
    pub fn gegeben(&self) -> bool {
        !matches!(self, Self::Offen)
    }

    /// The key of the chosen customer, if one is chosen.
    #[must_use]
    pub fn schluessel(&self) -> Option<&str> {
        match self {
            Self::Kunde(k) => Some(k),
            Self::Offen | Self::Keiner => None,
        }
    }

    /// The value for the request to the gate; `None` when the field is not given.
    #[must_use]
    pub fn json(&self) -> Option<serde_json::Value> {
        match self {
            Self::Offen => None,
            Self::Keiner => Some(serde_json::Value::Null),
            Self::Kunde(k) => Some(serde_json::Value::String(k.clone())),
        }
    }
}

impl From<Option<String>> for Kundenwahl {
    /// A decided customer: `None` is explicitly no customer.
    fn from(kunde: Option<String>) -> Self {
        kunde.map_or(Self::Keiner, Self::Kunde)
    }
}

/// A write of a person (section 6.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchreibAnfrage {
    /// The kind.
    pub art: Schreibart,
    /// The room.
    pub raum: String,
    /// The path of the note.
    pub pfad: String,
    /// The new text, for `anlegen` and `aendern`.
    pub inhalt: Option<String>,
    /// `auto` or a class; `None` means `auto`.
    pub klasse: Option<String>,
    /// The chosen customer.
    pub kunde: Kundenwahl,
    /// The reason of the person.
    pub grund: Option<String>,
    /// The sha256 of the state the person saw.
    pub vorher_sha256: Option<String>,
}

/// The result of a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Schreibergebnis {
    /// Written.
    Geschrieben {
        /// The room.
        raum: String,
        /// The path.
        pfad: String,
        /// The class written into the front matter.
        klasse: String,
        /// The customer written into the front matter.
        kunde: Option<String>,
        /// The sha256 of the written note.
        sha256: String,
    },
    /// The decision point waits for a second person (202).
    Offen {
        /// The key of the request at the decision point.
        kennung: String,
    },
}

/// An upload (section 6.4); the body comes separately as bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hochladen {
    /// The room.
    pub raum: String,
    /// The path of the file.
    pub pfad: String,
    /// `auto` or a class.
    pub klasse: String,
    /// The customer, or `None`.
    pub kunde: Option<String>,
    /// The reason of the person.
    pub grund: Option<String>,
}

/// The result of an upload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hochgeladen {
    /// The room.
    pub raum: String,
    /// The path of the file.
    pub pfad: String,
    /// The path of the companion note.
    pub begleitnotiz: String,
    /// The class.
    pub klasse: String,
    /// The customer.
    pub kunde: Option<String>,
}

/// The state of an approval at the decision point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freigabestand {
    /// `offen`.
    Offen,
    /// `erteilt`.
    Erteilt,
    /// `abgelehnt`.
    Abgelehnt,
    /// `abgelaufen`.
    Abgelaufen,
}

/// A route the chat offers (section 8.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRoute {
    /// The route of the settings.
    pub route: String,
    /// Whether the route is `cloud`.
    pub cloud: bool,
    /// The class of the route, or `None`.
    pub klasse: Option<String>,
    /// The model of the registry.
    pub modell: String,
}

/// Who wrote a message of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprecher {
    /// `person`.
    Person,
    /// `modell`.
    Modell,
}

/// One message of the history, which comes with every request from the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nachricht {
    /// Who wrote it.
    pub rolle: Sprecher,
    /// The text.
    pub text: String,
}

/// A chat request (section 6.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatAnfrage {
    /// The route; there is no default route.
    pub route: String,
    /// The customer of the conversation, or `None`.
    pub kunde: Option<String>,
    /// The history; the last message is from the person.
    pub nachrichten: Vec<Nachricht>,
}

/// A proposal of the model to set a class (section 8.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vorschlag {
    /// `vs-` and 32 lower hex digits.
    pub kennung: String,
    /// The room.
    pub raum: String,
    /// The path.
    pub pfad: String,
    /// The proposed class.
    pub klasse: String,
    /// The proposed customer.
    pub kunde: Option<String>,
    /// The class before, for the browser only.
    pub klasse_alt: Option<String>,
}

/// The tool a model called, without arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Werkzeug {
    /// `suche`.
    Suche,
    /// `lesen`.
    Lesen,
    /// `klasse_vorschlagen`.
    KlasseVorschlagen,
}

/// The end of a chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEnde {
    /// `fertig`.
    Fertig,
    /// `max_runden`.
    MaxRunden,
    /// `max_zeit`.
    MaxZeit,
    /// `fehler`.
    Fehler,
}

/// What a finished chat reports to part a for the log line `braind.zugriff` and the lines `ausgabe.gesperrt`. Part a writes
/// them; the chat has no connection to the protocol. The counts hold whatever `hinweis_gesperrt` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatBilanz {
    /// How the chat ended; the same value the event `ende` carried.
    pub ende: ChatEnde,
    /// The number of outputs that went to the person (hits and notes).
    pub anzahl: u32,
    /// The number of outputs R blocked.
    pub gesperrt: u32,
    /// The blocked outputs in groups, in the order of their first occurrence; the sum of `anzahl` is `gesperrt`.
    pub sperren: Vec<Sperre>,
}

/// The events of a chat (section 8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ereignis {
    /// `route`.
    Route {
        /// The route.
        route: String,
        /// The model.
        modell: String,
        /// `u-` and 32 lower hex digits.
        unterhaltung: String,
    },
    /// `text`.
    Text(String),
    /// `werkzeug`.
    Werkzeug(Werkzeug),
    /// `quellen`: only units R allows for person and route.
    Quellen(Vec<(Verweis, String)>),
    /// `gesperrt`.
    Gesperrt(u32),
    /// `vorschlag`.
    Vorschlag(Vorschlag),
    /// `fehler`.
    Fehler(Fehlercode),
    /// `ende`.
    Ende(ChatEnde),
}

/// The fields of the log line `braind.zugriff` that the caller sets (section 5.2); `vorher` and `zeit` come from the
/// chain library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zugriff {
    /// The route.
    pub weg: Weg,
    /// The HTTP status of the answer.
    pub status: u16,
    /// The number of units in the answer.
    pub anzahl: u32,
    /// The number of units R2 or R3 blocked.
    pub gesperrt: u32,
    /// The pseudonym, or `None` without a session.
    pub handelnd: Option<String>,
}

/// An error before readiness, with its exit code (section 10.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startfehler {
    /// `braind.aufruf`, exit 64.
    Aufruf,
    /// `braind.konfig_ungueltig`, exit 78.
    KonfigUngueltig,
    /// `braind.einstellungen_ungueltig`, exit 78.
    EinstellungenUngueltig,
    /// `braind.protokoll_ordner`, exit 78.
    ProtokollOrdner,
    /// `braind.kernabbild`, exit 5.
    Kernabbild,
    /// `braind.adresse_belegt`, exit 69.
    AdresseBelegt,
    /// `braind.intern`, exit 70: a part not built yet.
    Intern,
}

impl Startfehler {
    /// The code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Aufruf => "braind.aufruf",
            Self::KonfigUngueltig => "braind.konfig_ungueltig",
            Self::EinstellungenUngueltig => "braind.einstellungen_ungueltig",
            Self::ProtokollOrdner => "braind.protokoll_ordner",
            Self::Kernabbild => "braind.kernabbild",
            Self::AdresseBelegt => "braind.adresse_belegt",
            Self::Intern => "braind.intern",
        }
    }

    /// The exit code.
    #[must_use]
    pub fn exit(self) -> u8 {
        match self {
            Self::Aufruf => 64,
            Self::KonfigUngueltig | Self::EinstellungenUngueltig | Self::ProtokollOrdner => 78,
            Self::Kernabbild => 5,
            Self::AdresseBelegt => 69,
            Self::Intern => 70,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Betrieb, Fehlercode};

    #[test]
    fn betrieb_is_fail_closed() {
        assert_eq!(Betrieb::lesen(None), Betrieb::Aus);
        assert_eq!(Betrieb::lesen(Some("wartung")), Betrieb::Aus);
        assert_eq!(Betrieb::lesen(Some("Werkbank")), Betrieb::Aus);
        assert!(Betrieb::lesen(Some("werkbank")).laeuft());
        assert!(Betrieb::lesen(Some("angebunden")).laeuft());
    }

    #[test]
    fn codes_have_the_contract_form() {
        for c in [
            Fehlercode::BetriebAus,
            Fehlercode::NichtGefunden,
            Fehlercode::Intern,
            Fehlercode::Protokoll,
        ] {
            assert!(c.code().starts_with("braind."));
            assert!((400..=599).contains(&c.status()));
        }
        assert_eq!(Fehlercode::NichtGefunden.status(), 404);
    }
}
