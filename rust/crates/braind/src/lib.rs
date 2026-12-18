//! The brain service `braind` (contract `rust/spec/braind/README.md`, draft, version 1).
//!
//! `braind` speaks HTTP/1.1 on `127.0.0.1` with the browser of a person. It signs the person in through Forgejo, checks the
//! rule R (room, reading class of the person, route of a chat) for every output, writes only through the write gate
//! (`schreibtor`) and calls a model only through the registry and the model path. It keeps no second copy of a rule that
//! another contract keeps.
//!
//! The crate has three parts with fixed interfaces (contract, section 13). Each part owns its modules alone:
//!
//! - part a, HTTP and routing: [`http`], [`weg`] and `src/main.rs`;
//! - part b, rights and the write path: [`rechte`] and [`schreiben`];
//! - part c, chat and search: [`chat`] and [`suche`].
//!
//! The parts speak only through the traits [`Rechte`], [`Schreibweg`], [`Suche`] and [`Chat`] of this file. Part a calls all
//! four. Part c calls [`Rechte::pruefe`] for the rule R and [`Schreibweg::schreiben`] for a confirmed proposal; part b calls
//! no other part. This file and [`typen`] change only with an addendum of the contract.
//!
//! Every function that is not built yet answers fail closed: [`Fehlercode::Intern`], an empty list or `None`, never a
//! permission.

pub mod chat;
pub mod http;
pub mod rechte;
pub mod schreiben;
pub mod suche;
pub mod typen;
pub mod weg;

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

pub use typen::{
    Betrieb, ChatAnfrage, ChatBilanz, ChatEnde, ChatRoute, Einheit, Ereignis, Fehlercode, Frage,
    Freigabestand, Hinweis, Hochgeladen, Hochladen, Kundenwahl, Notiz, PersonSicht, Rolle,
    SchreibAnfrage, Schreibergebnis, Sitzungsdaten, Sortiergrund, Sortierstand, Sperre,
    Startfehler, Stufenstand, SuchAntwort, Urteil, Weise, Zugriff,
};

/// The configuration of section 10.2 (`$defs.konfig` of `braind.schema.json`). Secrets stand only as paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Konfig {
    /// The operating switch, read fail closed.
    pub betrieb: Betrieb,
    /// The origin of the surface, `https://…`; the header `Origin` must equal it.
    pub ursprung: String,
    /// The base of Forgejo on the loopback, `http://127.0.0.1:<port>` or `http://[::1]:<port>`.
    pub forgejo_basis: String,
    /// The public address of Forgejo that the browser is sent to for the sign-in (`https://…`).
    pub forgejo_oeffentlich: String,
    /// The client of the sign-in at Forgejo.
    pub client_id: String,
    /// The file of the client secret (mode 0600).
    pub client_geheimnis_datei: PathBuf,
    /// The file of the secret of the Forgejo events (mode 0600).
    pub ereignis_geheimnis_datei: PathBuf,
    /// The channel of the decision point for the kind `brain_mensch`.
    pub stelle_kanal: PathBuf,
    /// The uid of the account of the decision point (`stelle.uid`): the client expects it at the server and as the owner of
    /// the folder of the channel (contract 6, section 14.2).
    pub stelle_uid: u32,
    /// The key file of the proof `h1` of `braind` (`stelle.schluessel_h1_bm`, 32 bytes, mode exactly 0600 of the service
    /// account), or `None`: then `braind` gives no proof and asks no `mcp.anfragen`.
    pub stelle_schluessel_h1_bm: Option<PathBuf>,
    /// The registry of the chat: route and model.
    pub chat_routen: Vec<(String, String)>,
    /// The program `rangkern`.
    pub rangkern: PathBuf,
    /// The folder of the corpora per stage.
    pub stufen_ordner: PathBuf,
    /// The settings file of contract 2, handed to every search process and model path (`--einstellungen`).
    pub einstellungen: PathBuf,
    /// The folder of the protocol of the processes (`--protokoll`).
    pub protokoll_ordner: PathBuf,
    /// The folder of the sockets of the processes, of mode 0700, outside every enclosure.
    pub socket_ordner: PathBuf,
    /// The program of the model path (contract 8).
    pub modellweg: PathBuf,
    /// The target of every route of the registry that has a model path.
    pub modellziele: Vec<Modellziel>,
    /// The option `hinweis_gesperrt`.
    pub hinweis: Hinweis,
    /// Protected path patterns (sources, session notes).
    pub geschuetzt: Vec<String>,
}

/// The target of the model path of one route (`--ziel` and `--schluessel-datei` of contract 8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modellziel {
    /// The route of the registry.
    pub route: String,
    /// The base of the target, for example `http://127.0.0.1:11434/v1`.
    pub ziel: String,
    /// The file with the key of the target (mode 0600).
    pub schluessel_datei: PathBuf,
}

/// A group of the company settings (contract `regelebenen`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gruppe {
    /// The key of the group.
    pub schluessel: String,
    /// The pseudonyms of the members.
    pub mitglieder: Vec<String>,
}

/// The loaded settings: the same source as the gate of the workbench (A44). It is replaced as a whole when the file
/// changes; an invalid new file switches to [`Betrieb::Aus`] (section 10.3).
#[derive(Clone, Debug)]
pub struct Lage {
    /// The configuration.
    pub konfig: Konfig,
    /// The settings of contract 3.
    pub vorgabe: datentor::Vorgabe,
    /// The reading classes of the persons (`datentor person`, P4).
    pub personen: datentor::person::Personen,
    /// The groups of the company settings.
    pub gruppen: Vec<Gruppe>,
    /// The pseudonyms of the list `admins` of the company default (`rollen` mirrors it).
    pub admins: Vec<String>,
    /// The option LLM-Sortierung of the settings (contract 2, version 3, field `llm_sortierung`); `None` when it is off or
    /// absent (section 9, addendum 18.12.2026).
    pub sortierung: Option<suche::sortierung::Sortierwahl>,
    /// The block `schreiben` of the settings (contract 2, version 3, addendum 17.12.2026), in the form of the write gate. The
    /// block that is missing when the file has none.
    pub schreiben: schreibtor::Schreiben,
    /// The classes of the places (contract 2, version 3, field `orte`, A32). Empty when the file has none: no place has a class.
    pub orte: Vec<einstellungen::Ort>,
}

/// Part b: rooms, roles and the rule R (sections 3 and 4). Implemented by [`rechte::ForgejoRaeume`].
pub trait Rechte: Send + Sync {
    /// Finishes the sign-in: exchanges the code with the verifier at Forgejo, reads `GET /api/v1/user`, checks the form of
    /// the key and asks the decision point for the pseudonym (section 3.1).
    ///
    /// # Errors
    ///
    /// [`Fehlercode::KontoForm`], [`Fehlercode::ForgejoFehler`], [`Fehlercode::StelleStumm`].
    fn anmelden(
        &self,
        lage: &Lage,
        code: &str,
        verifier: &str,
    ) -> Result<Sitzungsdaten, Fehlercode>;

    /// The reading class of the person, only from `datentor::person::Personen::leseklasse`; `None` means none (P2).
    fn leseklasse(&self, lage: &Lage, person: &PersonSicht) -> Option<String>;

    /// Every room in which the person has a role, sorted by name (section 3.3).
    ///
    /// # Errors
    ///
    /// [`Fehlercode::ForgejoStumm`], [`Fehlercode::AnmeldungAbgelaufen`].
    fn raeume(&self, sitzung: &Sitzungsdaten) -> Result<Vec<(String, Rolle)>, Fehlercode>;

    /// The role of the person in one room; `None` means the room does not exist for the person.
    ///
    /// # Errors
    ///
    /// As [`Rechte::raeume`].
    fn rolle(&self, sitzung: &Sitzungsdaten, raum: &str) -> Result<Option<Rolle>, Fehlercode>;

    /// The rule R for one output of one unit (section 4.1 and 4.2).
    ///
    /// # Errors
    ///
    /// As [`Rechte::raeume`].
    fn pruefe(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Urteil, Fehlercode>;

    /// The code with which [`Rechte::pruefe`] blocked this unit for this output (`darf`, contract 3, for example
    /// `kundendaten-an-cloud`); `None` when it did not block it. The chat needs it for the lines `ausgabe.gesperrt`.
    ///
    /// # Errors
    ///
    /// As [`Rechte::raeume`].
    fn sperrgrund(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Option<String>, Fehlercode>;

    /// Reads a note through Forgejo with the token of the person, unfiltered; the caller checks R before any output.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`] for a missing note, as [`Rechte::raeume`] otherwise.
    fn notiz(&self, sitzung: &Sitzungsdaten, raum: &str, pfad: &str) -> Result<Notiz, Fehlercode>;

    /// The raw bytes of a file of a room for `GET /datei/…`, with the token of the person. The path must be one of an upload
    /// (an allowed ending). Rule R holds for the file as it does for a note: its class and customer are those of its companion
    /// note (`<pfad>.md`); a file without a companion note has the class of the default level. What the person may not read
    /// does not exist for it.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`] for a missing file, a file the person may not read and a room without a role, as
    /// [`Rechte::raeume`] otherwise.
    fn datei(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        raum: &str,
        pfad: &str,
    ) -> Result<Vec<u8>, Fehlercode>;

    /// Drops the cached roles of a room after a Forgejo event (section 6.6).
    fn raum_vergessen(&self, raum: &str);
}

/// Part b: every write through the write gate and the decision point (section 7). Implemented by
/// [`schreiben::Torweg`].
pub trait Schreibweg: Send + Sync {
    /// `anlegen`, `aendern` and `umklassieren` with origin `mensch`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`], [`Fehlercode::SchreibrechtFehlt`], [`Fehlercode::ZielGesperrt`],
    /// [`Fehlercode::ZielVorhanden`], [`Fehlercode::StandVeraltet`], the `Tor…` codes, [`Fehlercode::StelleStumm`],
    /// [`Fehlercode::ForgejoStumm`].
    fn schreiben(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<Schreibergebnis, Fehlercode>;

    /// The checks of [`Schreibweg::schreiben`] up to the answer of the write gate, without writing and without the decision
    /// point: for a proposal of the chat (contract `braind` 8.4). `Ok` when the gate would write or would ask for an
    /// approval.
    ///
    /// # Errors
    ///
    /// As [`Schreibweg::schreiben`].
    fn vorpruefen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &SchreibAnfrage,
    ) -> Result<(), Fehlercode>;

    /// An upload without a model (A58): file and companion note in one commit.
    ///
    /// # Errors
    ///
    /// As [`Schreibweg::schreiben`], and [`Fehlercode::Dateiart`].
    fn hochladen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &Hochladen,
        koerper: &[u8],
    ) -> Result<Hochgeladen, Fehlercode>;

    /// The state of an approval of this person at the decision point.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`] for an unknown or foreign key, [`Fehlercode::StelleStumm`].
    fn freigabe_stand(
        &self,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Freigabestand, Fehlercode>;

    /// Redeems a granted approval and calls the gate a second time.
    ///
    /// # Errors
    ///
    /// As [`Schreibweg::freigabe_stand`] and [`Schreibweg::schreiben`].
    fn freigabe_einloesen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode>;
}

/// Part c: the search processes per stage (section 9). Implemented by [`suche::Stufen`].
pub trait Suche: Send + Sync {
    /// A search; every hit and every reference of a hit has passed [`Rechte::pruefe`] with `weise`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::SucheStumm`], [`Fehlercode::PersonOhneLeseklasse`], and the errors of [`Rechte`].
    fn suchen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        frage: &Frage,
        weise: &Weise,
    ) -> Result<SuchAntwort, Fehlercode>;

    /// The state of every stage for the diagnosis (A125).
    fn stufen(&self) -> Vec<Stufenstand>;

    /// Ends every search process (`betrieb: aus` and the end of the service).
    fn beenden(&self);
}

/// Part c: the chat (section 8). Implemented by [`chat::Gespraech`].
pub trait Chat: Send + Sync {
    /// The routes of the registry that the settings know and whose model is selectable.
    fn routen(&self, lage: &Lage) -> Vec<ChatRoute>;

    /// Runs one chat request. Every event goes to `senke`; a `false` from it ends the chat (the browser left). The result
    /// carries the counts for the log (`anzahl`, `gesperrt`) and the blocked outputs in groups.
    ///
    /// # Errors
    ///
    /// Before the first event: [`Fehlercode::AnfrageUngueltig`], [`Fehlercode::RouteUnbekannt`],
    /// [`Fehlercode::RouteOhneKlasse`], [`Fehlercode::NichtGefunden`] (customer not reachable on the route). After it, an
    /// error is the event `fehler` and the end `fehler`.
    fn fuehren(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        anfrage: &ChatAnfrage,
        senke: &mut dyn FnMut(&Ereignis) -> bool,
    ) -> Result<ChatBilanz, Fehlercode>;

    /// Whether the model path of a route of the registry answers now, for the diagnosis (`GET /diagnose`). A route that is not
    /// in the registry, and a model path that does not answer in time, are not reachable.
    fn erreichbar(&self, lage: &Lage, route: &str) -> bool;

    /// Confirms a proposal of the person (A38); then the path of `klasse.setzen` runs with origin `mensch`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`] for an unknown, foreign, expired, used or changed proposal; else as
    /// [`Schreibweg::schreiben`].
    fn bestaetigen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        kennung: &str,
    ) -> Result<Schreibergebnis, Fehlercode>;

    /// Drops a proposal of the person.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::NichtGefunden`].
    fn verwerfen(&self, sitzung: &Sitzungsdaten, kennung: &str) -> Result<(), Fehlercode>;
}

/// The service: the settings and the four parts. Part a builds it in `src/main.rs` and hands it to [`weg`].
pub struct Dienst {
    /// The settings, replaced as a whole on a change of the file.
    pub lage: RwLock<Arc<Lage>>,
    /// Part b, rights.
    pub rechte: Arc<dyn Rechte>,
    /// Part b, write path.
    pub schreibweg: Arc<dyn Schreibweg>,
    /// Part c, search.
    pub suche: Arc<dyn Suche>,
    /// Part c, chat.
    pub chat: Arc<dyn Chat>,
}
