//! The thin decision point (contract 6, `rust/spec/stelle/README.md`): session start and the release of each
//! MCP write call.
//!
//! The core is two functions without input and output, clock or randomness: [`laden`] checks the settings file
//! and builds the state, [`entscheide`] decides one event and returns the new state, the answer and the lines of
//! the event. The shell around the core (contract 6, section 13: sockets, writing the lines) is not here; it gets
//! the lines of one event as one sequence through [`Ergebnis::zeilen_texte`] or [`verketten`].

mod code;
pub mod einsicht;
pub mod einstellungen;
mod form;
pub mod hersteller;
// The shell builds on every system; its parts for one system stand behind `cfg` inside.
pub mod huelle;
mod kern;
pub mod modellklassen;
pub mod pflicht;
pub mod pruefer;
pub mod routenfreigaben;
pub mod schein;
pub mod start;
mod worker;
mod zeile;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

pub use crate::einstellungen::Einstellungen;
pub use ::einstellungen::Routenart;
pub use code::Code;
pub use einsicht::{AntragEintrag, Antragszustand, EinsichtRegeln, Einsichtregel, Rolle, Rollen};
pub use hersteller::{HerstellerRegeln, Herstellerfall, Zugangszustand};
pub use kern::{Rueckweg, Schritt, entscheide, entscheide_als, entscheide_mit, entscheide_mit_als};
pub use pflicht::Regeldatei;
pub use pruefer::{
    HANDELN_FENSTER_MS, Nachweispruefer, PrueferH1, herausforderung, herausforderung_abnahme,
    herausforderung_handeln, nachweis_h1,
};
pub use schein::Scheinschluessel;

/// The key of `h1` for the service of the human: under Unix [`huelle::schluessel_lesen`]. Other systems read no key, so their
/// service issues no proof and every release ends with `schluessel_fehlt`.
///
/// One function with the systems inside: cargo-mutants reads the source without `cfg`, so a second function only for other
/// systems would give mutants that the Unix gate never compiles. This way every mutant replaces the Unix body as well.
#[must_use]
pub fn schluessel_h1(pfad: &std::path::Path) -> Option<[u8; 32]> {
    #[cfg(unix)]
    let schluessel = huelle::schluessel_lesen(pfad).ok();
    #[cfg(not(unix))]
    let schluessel = {
        let _ = pfad;
        None
    };
    schluessel
}
pub mod sys;
pub use worker::{VORGABE_MAX, WorkerRegeln, worker_regeln_lesen};
pub use zeile::{Einsichtzeile, Ende, Protokollzeile, Schreibaufruf, verketten};

/// The largest time in milliseconds: 9999-12-31T23:59:59.999Z.
pub const ZEIT_MAX: i64 = 253_402_300_799_999;

/// The kind of the caller, as the transport layer measures it (section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufrufer {
    /// The core service of the sessions.
    Kern,
    /// The MCP hub of a session.
    Hub,
    /// The bridge of the interface for the signed-in human.
    Mensch,
    /// The brain service (version 2, section 3).
    Brain,
    /// The brain service on behalf of a signed-in human (version 2, section 3; addendum `fassung2/pseudonym`).
    BrainMensch,
    /// The access of the maker (version 2, section 3).
    Hersteller,
    /// The console of a person with the role `einsicht` (`wb protokoll`; version 2, section 4.6, addendum 18.12.2026): only
    /// `einsicht.anfragen` and `antrag.ergebnis`, without a proof `h1`; the person comes from the measured account.
    Konsole,
    /// Any process inside the enclosure of a run.
    Agent,
    /// The clock of the point itself.
    Takt,
    /// The measurement failed or found no kind.
    Unbekannt,
}

impl Aufrufer {
    /// The fixed text of the kind.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Kern => "kern",
            Self::Hub => "hub",
            Self::Mensch => "mensch",
            Self::Brain => "brain",
            Self::BrainMensch => "brain_mensch",
            Self::Hersteller => "hersteller",
            Self::Konsole => "konsole",
            Self::Agent => "agent",
            Self::Takt => "takt",
            Self::Unbekannt => "unbekannt",
        }
    }
}

/// One operation with its input as JSON value (section 4; version 2, section 1.1).
#[derive(Debug, Clone, PartialEq)]
pub enum Vorgang {
    /// `sitzung.starten`.
    SitzungStarten(Value),
    /// `mcp.anfragen`.
    McpAnfragen(Value),
    /// `mcp.entscheiden`.
    McpEntscheiden(Value),
    /// `mcp.einloesen`.
    McpEinloesen(Value),
    /// `mcp.offene`.
    McpOffene(Value),
    /// `mcp.stand`.
    McpStand(Value),
    /// `ablauf.pruefen`.
    AblaufPruefen(Value),
    /// `person.pseudonym` (section 14.4).
    PersonPseudonym(Value),
    /// `worker.anfordern` (section 14.5).
    WorkerAnfordern(Value),
    /// `entwurf.abnehmen` (section 17).
    EntwurfAbnehmen(Value),
    /// `einsicht.anfragen` (version 2, section 4.6).
    EinsichtAnfragen(Value),
    /// `antrag.bestaetigen` (version 2, sections 4.5 and 4.6; requests of a look only).
    AntragBestaetigen(Value),
    /// `antrag.offene` (version 2, section 4.6).
    AntragOffene(Value),
    /// `antrag.ergebnis`: the pick-up of a confirmed look (version 2, section 4.6).
    AntragErgebnis(Value),
    /// `pflicht.aendern`: tighten a duty, or ask to loosen it (version 2, section 4.5).
    PflichtAendern(Value),
    /// `hersteller.gewaehren`: grant an access of the maker (version 2, section 4.1).
    HerstellerGewaehren(Value),
    /// `hersteller.beenden`: end an access of the maker (version 2, section 4.1).
    HerstellerBeenden(Value),
    /// `hersteller.zugriff`: one request of the program of the maker (version 2, section 4.1).
    HerstellerZugriff(Value),
}

impl Vorgang {
    /// The operation of this name with its input, or `None` for a name the core does not know.
    #[must_use]
    pub fn aus_name(name: &str, eingabe: Value) -> Option<Self> {
        Some(match name {
            "sitzung.starten" => Self::SitzungStarten(eingabe),
            "mcp.anfragen" => Self::McpAnfragen(eingabe),
            "mcp.entscheiden" => Self::McpEntscheiden(eingabe),
            "mcp.einloesen" => Self::McpEinloesen(eingabe),
            "mcp.offene" => Self::McpOffene(eingabe),
            "mcp.stand" => Self::McpStand(eingabe),
            "ablauf.pruefen" => Self::AblaufPruefen(eingabe),
            "person.pseudonym" => Self::PersonPseudonym(eingabe),
            "worker.anfordern" => Self::WorkerAnfordern(eingabe),
            "entwurf.abnehmen" => Self::EntwurfAbnehmen(eingabe),
            "einsicht.anfragen" => Self::EinsichtAnfragen(eingabe),
            "antrag.bestaetigen" => Self::AntragBestaetigen(eingabe),
            "antrag.offene" => Self::AntragOffene(eingabe),
            "antrag.ergebnis" => Self::AntragErgebnis(eingabe),
            "pflicht.aendern" => Self::PflichtAendern(eingabe),
            "hersteller.gewaehren" => Self::HerstellerGewaehren(eingabe),
            "hersteller.beenden" => Self::HerstellerBeenden(eingabe),
            "hersteller.zugriff" => Self::HerstellerZugriff(eingabe),
            _ => return None,
        })
    }

    /// The name of the operation.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::SitzungStarten(_) => "sitzung.starten",
            Self::McpAnfragen(_) => "mcp.anfragen",
            Self::McpEntscheiden(_) => "mcp.entscheiden",
            Self::McpEinloesen(_) => "mcp.einloesen",
            Self::McpOffene(_) => "mcp.offene",
            Self::McpStand(_) => "mcp.stand",
            Self::AblaufPruefen(_) => "ablauf.pruefen",
            Self::PersonPseudonym(_) => "person.pseudonym",
            Self::WorkerAnfordern(_) => "worker.anfordern",
            Self::EntwurfAbnehmen(_) => "entwurf.abnehmen",
            Self::EinsichtAnfragen(_) => "einsicht.anfragen",
            Self::AntragBestaetigen(_) => "antrag.bestaetigen",
            Self::AntragOffene(_) => "antrag.offene",
            Self::AntragErgebnis(_) => "antrag.ergebnis",
            Self::PflichtAendern(_) => "pflicht.aendern",
            Self::HerstellerGewaehren(_) => "hersteller.gewaehren",
            Self::HerstellerBeenden(_) => "hersteller.beenden",
            Self::HerstellerZugriff(_) => "hersteller.zugriff",
        }
    }

    /// The input of the operation.
    #[must_use]
    pub fn eingabe(&self) -> &Value {
        match self {
            Self::SitzungStarten(e)
            | Self::McpAnfragen(e)
            | Self::McpEntscheiden(e)
            | Self::McpEinloesen(e)
            | Self::McpOffene(e)
            | Self::McpStand(e)
            | Self::AblaufPruefen(e)
            | Self::PersonPseudonym(e)
            | Self::WorkerAnfordern(e)
            | Self::EntwurfAbnehmen(e)
            | Self::EinsichtAnfragen(e)
            | Self::AntragBestaetigen(e)
            | Self::AntragOffene(e)
            | Self::AntragErgebnis(e)
            | Self::PflichtAendern(e)
            | Self::HerstellerGewaehren(e)
            | Self::HerstellerBeenden(e)
            | Self::HerstellerZugriff(e) => e,
        }
    }

    /// The single kind of caller allowed for the operation (section 3).
    #[must_use]
    pub fn erlaubt(&self) -> Aufrufer {
        match self {
            Self::SitzungStarten(_) | Self::PersonPseudonym(_) | Self::WorkerAnfordern(_) => {
                Aufrufer::Kern
            }
            Self::McpAnfragen(_) | Self::McpEinloesen(_) | Self::McpStand(_) => Aufrufer::Hub,
            Self::McpEntscheiden(_)
            | Self::McpOffene(_)
            | Self::EntwurfAbnehmen(_)
            | Self::EinsichtAnfragen(_)
            | Self::AntragBestaetigen(_)
            | Self::AntragOffene(_)
            | Self::AntragErgebnis(_)
            | Self::PflichtAendern(_)
            | Self::HerstellerGewaehren(_)
            | Self::HerstellerBeenden(_) => Aufrufer::Mensch,
            Self::HerstellerZugriff(_) => Aufrufer::Hersteller,
            Self::AblaufPruefen(_) => Aufrufer::Takt,
        }
    }

    /// Whether the kind may call the operation (stage 2): the kind of [`Vorgang::erlaubt`]; `brain_mensch` also for
    /// `person.pseudonym` (addendum `fassung2/pseudonym`, section 2) and for `mcp.anfragen`, `mcp.stand` and `mcp.einloesen`
    /// (version 2, section 3; addendum 17.12.2026 of section 14.1); `konsole` only for `einsicht.anfragen` and `antrag.ergebnis`
    /// (version 2, section 4.6, addendum 18.12.2026).
    #[must_use]
    pub fn zugelassen(&self, aufrufer: Aufrufer) -> bool {
        aufrufer == self.erlaubt()
            || (aufrufer == Aufrufer::BrainMensch
                && matches!(
                    self,
                    Self::PersonPseudonym(_)
                        | Self::McpAnfragen(_)
                        | Self::McpStand(_)
                        | Self::McpEinloesen(_)
                ))
            || (aufrufer == Aufrufer::Konsole
                && matches!(self, Self::EinsichtAnfragen(_) | Self::AntragErgebnis(_)))
    }
}

/// One event: the measured caller and the operation with its input.
#[derive(Debug, Clone, PartialEq)]
pub struct Ereignis {
    /// Kind of the caller, measured by the transport layer.
    pub aufrufer: Aufrufer,
    /// Operation with its input.
    pub vorgang: Vorgang,
}

/// The state of a request (section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anfragezustand {
    /// Waiting for the decision of a human.
    Offen,
    /// Released, waiting for the hub to redeem.
    Erteilt,
    /// Refused by a human (end).
    Abgelehnt,
    /// The deadline passed (end).
    Abgelaufen,
    /// Redeemed by the hub (end).
    Eingeloest,
}

impl Anfragezustand {
    /// The fixed text of the state.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Offen => "offen",
            Self::Erteilt => "erteilt",
            Self::Abgelehnt => "abgelehnt",
            Self::Abgelaufen => "abgelaufen",
            Self::Eingeloest => "eingeloest",
        }
    }
}

/// A started session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sitzung {
    pub(crate) route: String,
    pub(crate) kunde: Option<String>,
    pub(crate) harness: String,
    /// The orchestrator of a worker (started with a promise, section 15.2), `None` for any other session.
    pub(crate) orchestrator: Option<String>,
    /// The account the service named for the start (stage 16b); it stays in memory and never goes into a line.
    pub(crate) konto: Option<routenfreigaben::Konto>,
}

/// A promise of `worker.anfordern` (section 15.3): for which orchestrator and with which values the worker may start, and
/// until when. It is used up by the start it binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Zusage {
    pub(crate) orchestrator: String,
    pub(crate) harness: String,
    pub(crate) modell: String,
    pub(crate) effort: String,
    pub(crate) route: String,
    pub(crate) kunde: Option<String>,
    /// The end of the deadline: the promise holds while the time is below it.
    pub(crate) bis: i64,
}

impl Zusage {
    /// Section 15.2, stage 4 step 2: the promise belongs to this orchestrator, and `harness`, `modell`, `effort`, `route` and
    /// `kunde` of the start equal its values exactly. A start without `effort` (start structure version 1) never matches.
    pub(crate) fn bindet(&self, orchestrator: &str, start: &start::Start) -> bool {
        self.orchestrator == orchestrator
            && self.harness == start.harness
            && self.modell == start.modell
            && start.effort.as_deref() == Some(self.effort.as_str())
            && self.route == start.route
            && self.kunde == start.kunde
    }
}

/// A request with a release (never an argument, only its digest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Anfrage {
    /// The kind that asked: only it may ask for the state and redeem (version 2, section 4.4).
    pub(crate) art: Aufrufer,
    pub(crate) server: String,
    pub(crate) werkzeug: String,
    /// The session, `None` for a request of `brain_mensch` outside of every session (version 2, section 4).
    pub(crate) sitzung: Option<String>,
    /// Only another person than `person` may release (version 2, section 4.3); only `brain_mensch` sets it.
    pub(crate) zweite_person: bool,
    pub(crate) person: String,
    pub(crate) digest: String,
    /// The preview, only while the request is open.
    pub(crate) vorschau: Option<String>,
    pub(crate) vorschau_sha256: Option<String>,
    pub(crate) angefragt_ms: i64,
    pub(crate) entscheidend: Option<String>,
    pub(crate) entschieden_ms: Option<i64>,
    pub(crate) zustand: Anfragezustand,
    /// End of the running deadline.
    pub(crate) bis: i64,
    /// Redeem deadline of the server, taken when the request was made.
    pub(crate) einloesefrist_ms: i64,
}

/// The store of contract 9 (section 4) as the core sees it: the pseudonym of a person to her identifier. The shell
/// holds the store; the core calls it once for each `person.pseudonym` after stages 0 to 3, like the proof checker.
pub trait Personenspeicher: Send + Sync {
    /// The pseudonym `ps_<32 hex>` of the person with this identifier, a new person when unknown; `None` for any
    /// failure of the store, then there is no pseudonym (`stelle.person_fehler`).
    fn pseudonym(&self, kennung: &str, jetzt_ms: i64) -> Option<String>;
}

/// The state of the point. It lives in memory only (E1): a new [`laden`] starts empty.
#[derive(Clone)]
pub struct Zustand {
    pub(crate) einstellungen: Einstellungen,
    pub(crate) pruefer: Arc<dyn Nachweispruefer>,
    /// The checker of the challenge `mcp.handeln` of `brain_mensch` with its own key `schluessel_h1_bm` (addendum 17.12.2026 of
    /// section 14.1, point 3b). `pruefer` never checks it, and this one checks nothing else. Without it every `mcp.anfragen` of
    /// `brain_mensch` is refused (`stelle.nachweis_ungueltig`).
    pub(crate) pruefer_bm: Option<Arc<dyn Nachweispruefer>>,
    /// The store of contract 9 behind `person.pseudonym`, set by the shell; without it there is no pseudonym.
    pub(crate) personen: Option<Arc<dyn Personenspeicher>>,
    /// The own key of the point for the slip of the holder (section 20), set by the shell; without it `mcp.einloesen` carries
    /// no slip, and the holder refuses the call (`halter.schein_fehlt`, fail closed).
    pub(crate) schein: Option<Arc<Scheinschluessel>>,
    /// The rules of the admins for workers, set by the shell from the default; without them every request is refused.
    pub(crate) worker: Option<WorkerRegeln>,
    /// The effective entries of `modellklassen` of the level `firma` for stage 16a (section 4, "Stufe 16a an der Stelle"), set
    /// by the shell from the company default. `Err` for a source that cannot be read or is not safe: every start with a
    /// customer is blocked. Without a company default there is no entry (safe default).
    pub(crate) modellklassen: modellklassen::Eintraege,
    /// The route releases per account for stage 16b (section 4, "Stufe 16b an der Stelle"), set by the shell from the company
    /// default. Without this call there is no field: every route for every account.
    pub(crate) routenfreigaben: routenfreigaben::Stand,
    pub(crate) sitzungen: BTreeMap<String, Sitzung>,
    /// Requests by their number n.
    pub(crate) anfragen: BTreeMap<u64, Anfrage>,
    pub(crate) zaehler: u64,
    /// Promises of `worker.anfordern` by their number n (section 15.3); a restart drops them all.
    pub(crate) zusagen: BTreeMap<u64, Zusage>,
    /// The counter of promise identifiers: only issued promises count.
    pub(crate) zusage_zaehler: u64,
    /// The window of the flood limit and the number of `person.pseudonym` of `brain_mensch` in it that passed stage 4
    /// (addendum `fassung2/pseudonym`, section 4); a restart starts it anew (E1).
    pub(crate) pseudonym_fenster: (i64, u32),
    /// The nonces of valid proofs of `brain_mensch` with their `bis_ms` (version 2, section 5): a second use is refused; a
    /// restart forgets them (E1). The clock `ablauf.pruefen` drops a nonce once its `bis_ms` has come, since the window then
    /// refuses its proof anyway (addendum 17.12.2026, M3).
    /// (E1).
    pub(crate) nonces: BTreeMap<String, i64>,
    /// The window of the limit of `mcp.anfragen` of `brain_mensch` and the number of valid requests in it (addendum
    /// 17.12.2026, M3); a restart starts it anew.
    pub(crate) handeln_fenster: (i64, u32),
    /// The roles of the company file (version 2, section 2, B09), set by the shell; without them nobody has a role.
    pub(crate) rollen: Rollen,
    /// The settings of a look (regelebenen 15.1.4), set by the shell from the company default; without them the defaults.
    pub(crate) einsicht: EinsichtRegeln,
    /// Requests of a look by their number n (version 2, section 4.6); a restart drops them all (E1).
    pub(crate) antraege: BTreeMap<u64, einsicht::Antrag>,
    /// The counter of the identifiers `an-<laden_ms>-<n>`, shared by the requests of a look and of a duty.
    pub(crate) antrag_zaehler: u64,
    /// Requests to loosen a duty by their number n (version 2, section 4.5); a restart drops them all (E1).
    pub(crate) pflicht_antraege: BTreeMap<u64, pflicht::PflichtAntrag>,
    /// The rule file of the level `firma` with the duties (version 2, section 4.5), set by the shell; without it the point
    /// knows no duty, and every `pflicht.aendern` ends with `stelle.pflicht_unbekannt`.
    pub(crate) regeldatei: Option<Regeldatei>,
    /// The rules of the access of the maker (version 2, section 4.1); the default is the case `kein`.
    pub(crate) hersteller: HerstellerRegeln,
    /// Accesses of the maker by their number n; a restart drops them all without a line (E1, version 2, L1).
    pub(crate) zugaenge: BTreeMap<u64, hersteller::Zugang>,
    /// The counter of the identifiers `hz-<laden_ms>-<n>`.
    pub(crate) zugang_zaehler: u64,
    pub(crate) laden_ms: i64,
    pub(crate) zeit_max: i64,
    /// The time of the last line of the chain at the start, 0 without one (version 2, section 5, addendum 17.12.2026, floor
    /// against a clock that went back over a restart): a proof `mcp.handeln` needs `bis_ms` more than the window after it.
    pub(crate) kette_ms: i64,
}

impl Zustand {
    /// The request identifier of the number n: `mf-<laden_ms>-<n>`.
    pub(crate) fn kennung(&self, n: u64) -> String {
        format!("mf-{}-{n}", self.laden_ms)
    }

    /// The identifier of a request of a look of the number n: `an-<laden_ms>-<n>` (version 2, section 4).
    pub(crate) fn antrag_kennung(&self, n: u64) -> String {
        format!("an-{}-{n}", self.laden_ms)
    }

    /// Every request of a look or of a duty (also the ended ones) with its state, by identifier.
    #[must_use]
    pub fn antraege(&self) -> BTreeMap<String, Antragszustand> {
        self.antraege
            .iter()
            .map(|(n, a)| (self.antrag_kennung(*n), a.zustand))
            .chain(
                self.pflicht_antraege
                    .iter()
                    .map(|(n, a)| (self.antrag_kennung(*n), a.zustand)),
            )
            .collect()
    }

    /// The identifier of an access of the maker of the number n: `hz-<laden_ms>-<n>` (version 2, section 4).
    pub(crate) fn zugang_kennung(&self, n: u64) -> String {
        format!("hz-{}-{n}", self.laden_ms)
    }

    /// Every access of the maker (also the ended ones) with its state, by identifier.
    #[must_use]
    pub fn zugaenge(&self) -> BTreeMap<String, Zugangszustand> {
        self.zugaenge
            .iter()
            .map(|(n, g)| (self.zugang_kennung(*n), g.zustand))
            .collect()
    }

    /// The state with the rules of the access of the maker (version 2, section 4.1). Without this call the case is `kein`.
    #[must_use]
    pub fn mit_hersteller(mut self, regeln: HerstellerRegeln) -> Self {
        self.hersteller = regeln;
        self
    }

    /// The state with the rule file of the level `firma` and its duties (version 2, section 4.5).
    #[must_use]
    pub fn mit_regeldatei(mut self, datei: Regeldatei) -> Self {
        self.regeldatei = Some(datei);
        self
    }

    /// The rule file with the duties as the core holds them now, `None` without one.
    #[must_use]
    pub fn regeldatei(&self) -> Option<&Regeldatei> {
        self.regeldatei.as_ref()
    }

    /// The state with the roles of the company file (version 2, section 2, B09).
    #[must_use]
    pub fn mit_rollen(mut self, rollen: Rollen) -> Self {
        self.rollen = rollen;
        self
    }

    /// The state with the settings of a look of the company (regelebenen 15.1.4).
    #[must_use]
    pub fn mit_einsicht(mut self, regeln: EinsichtRegeln) -> Self {
        self.einsicht = regeln;
        self
    }

    /// The settings of a look the core works with.
    #[must_use]
    pub fn einsicht(&self) -> &EinsichtRegeln {
        &self.einsicht
    }

    /// The promise identifier of the number n: `zs-<laden_ms>-<n>` (section 15.3).
    pub(crate) fn zusage_kennung(&self, n: u64) -> String {
        format!("zs-{}-{n}", self.laden_ms)
    }

    /// The started sessions, sorted.
    #[must_use]
    pub fn sitzungen(&self) -> Vec<String> {
        self.sitzungen.keys().cloned().collect()
    }

    /// Every request (also the ended ones) with its state, by identifier.
    #[must_use]
    pub fn anfragen(&self) -> BTreeMap<String, Anfragezustand> {
        self.anfragen
            .iter()
            .map(|(n, a)| (self.kennung(*n), a.zustand))
            .collect()
    }

    /// The counter of request identifiers.
    #[must_use]
    pub fn zaehler(&self) -> u64 {
        self.zaehler
    }

    /// The load time.
    #[must_use]
    pub fn laden_ms(&self) -> i64 {
        self.laden_ms
    }

    /// The highest time seen.
    #[must_use]
    pub fn zeit_max(&self) -> i64 {
        self.zeit_max
    }

    /// The checked settings.
    #[must_use]
    pub fn einstellungen(&self) -> &Einstellungen {
        &self.einstellungen
    }

    /// The state with the own checker of `brain_mensch` for `mcp.handeln` (key `schluessel_h1_bm`, addendum 17.12.2026 of
    /// section 14.1, point 3b).
    #[must_use]
    pub fn mit_pruefer_bm(mut self, pruefer: Box<dyn Nachweispruefer>) -> Self {
        self.pruefer_bm = Some(Arc::from(pruefer));
        self
    }

    /// The state with the own key for the slip of the holder (section 20).
    #[must_use]
    pub fn mit_schein(mut self, schluessel: Scheinschluessel) -> Self {
        self.schein = Some(Arc::new(schluessel));
        self
    }

    /// The state with the time of the last line of its chain (the shell reads it at the start; version 2, section 5, addendum
    /// 17.12.2026).
    #[must_use]
    pub fn mit_kette_ms(mut self, kette_ms: i64) -> Self {
        self.kette_ms = kette_ms;
        self
    }

    /// The state with the store of contract 9 behind `person.pseudonym` (section 14.4).
    #[must_use]
    pub fn mit_personen(mut self, personen: Arc<dyn Personenspeicher>) -> Self {
        self.personen = Some(personen);
        self
    }

    /// The state with the rules of the admins for workers (section 14.5), or without any (`None`).
    #[must_use]
    pub fn mit_worker_regeln(mut self, regeln: Option<WorkerRegeln>) -> Self {
        self.worker = regeln;
        self
    }

    /// The state with the effective entries of `modellklassen` for stage 16a (section 4, "Stufe 16a an der Stelle"): `Ok` with
    /// the entries of the level `firma`, `Err` for a source that cannot be read or is not safe (then every start with a
    /// customer is blocked). Without this call there is no entry.
    #[must_use]
    pub fn mit_modellklassen(mut self, eintraege: modellklassen::Eintraege) -> Self {
        self.modellklassen = eintraege;
        self
    }

    /// The state with the route releases per account for stage 16b (section 4, "Stufe 16b an der Stelle"): `Ok(None)` without
    /// the field, `Ok(Some)` with it, `Err` for a company default that cannot be read or is not safe (then every start is
    /// blocked). Without this call every route is free for every account.
    #[must_use]
    pub fn mit_routenfreigaben(mut self, stand: routenfreigaben::Stand) -> Self {
        self.routenfreigaben = stand;
        self
    }

    /// Every field of the state except the checker as one JSON value, for tests and diagnosis. It holds the
    /// previews of open requests; it never goes into a line.
    #[must_use]
    pub fn abbild(&self) -> Value {
        let sitzungen: serde_json::Map<String, Value> = self
            .sitzungen
            .iter()
            .map(|(k, s)| {
                (
                    k.clone(),
                    json!({"route": s.route, "kunde": s.kunde, "harness": s.harness, "orchestrator": s.orchestrator}),
                )
            })
            .collect();
        let anfragen: serde_json::Map<String, Value> = self
            .anfragen
            .iter()
            .map(|(n, a)| {
                let wert = json!({
                    "art": a.art.text(), "zweite_person": a.zweite_person,
                    "server": a.server, "werkzeug": a.werkzeug, "sitzung": a.sitzung, "person": a.person,
                    "digest": a.digest, "vorschau": a.vorschau, "vorschau_sha256": a.vorschau_sha256,
                    "zeit_anfrage": a.angefragt_ms, "entscheidend": a.entscheidend,
                    "zeit_entscheidung": a.entschieden_ms, "zustand": a.zustand.text(), "bis": a.bis,
                    "einloesefrist_ms": a.einloesefrist_ms,
                });
                (self.kennung(*n), wert)
            })
            .collect();
        let zusagen: serde_json::Map<String, Value> = self
            .zusagen
            .iter()
            .map(|(n, z)| {
                let wert = json!({
                    "orchestrator": z.orchestrator, "harness": z.harness, "modell": z.modell, "effort": z.effort,
                    "route": z.route, "kunde": z.kunde, "bis": z.bis,
                });
                (self.zusage_kennung(*n), wert)
            })
            .collect();
        let antraege: serde_json::Map<String, Value> = self
            .antraege
            .iter()
            .map(|(n, a)| {
                let wert = json!({
                    "antragsteller": a.antragsteller, "quelle": a.quelle, "monat": a.monat, "zweck": a.zweck,
                    "zweiter": a.zweiter, "zustand": a.zustand.text(), "bis": a.bis,
                });
                (self.antrag_kennung(*n), wert)
            })
            .collect();
        let pflicht_antraege: serde_json::Map<String, Value> = self
            .pflicht_antraege
            .iter()
            .map(|(n, a)| {
                let wert = json!({
                    "antragsteller": a.antragsteller, "pflicht": a.pflicht, "wert": a.wert, "zweiter": a.zweiter,
                    "zustand": a.zustand.text(), "bis": a.bis,
                });
                (self.antrag_kennung(*n), wert)
            })
            .collect();
        let zugaenge: serde_json::Map<String, Value> = self
            .zugaenge
            .iter()
            .map(|(n, g)| {
                let wert = json!({"bis": g.bis, "zustand": g.zustand.text()});
                (self.zugang_kennung(*n), wert)
            })
            .collect();
        json!({
            "pflicht_antraege": pflicht_antraege,
            "pflichten": self.regeldatei.as_ref().map(Regeldatei::pflichten),
            "hersteller": format!("{:?}", self.hersteller),
            "zugaenge": zugaenge,
            "zugang_zaehler": self.zugang_zaehler,
            "einstellungen": format!("{:?}", self.einstellungen),
            "rollen": self.rollen.anzahl(),
            "einsicht": format!("{:?}", self.einsicht),
            "antraege": antraege,
            "antrag_zaehler": self.antrag_zaehler,
            "modellklassen": format!("{:?}", self.modellklassen),
            "sitzungen": sitzungen,
            "anfragen": anfragen,
            "zusagen": zusagen,
            "zusage_zaehler": self.zusage_zaehler,
            "pseudonym_fenster": [self.pseudonym_fenster.0, self.pseudonym_fenster.1],
            "nonces": self.nonces.len(),
            "zaehler": self.zaehler,
            "laden_ms": self.laden_ms,
            "zeit_max": self.zeit_max,
        })
    }
}

impl fmt::Debug for Zustand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Zustand {}", self.abbild())
    }
}

/// One entry of the answer of `mcp.offene`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offen {
    /// Request identifier.
    pub anfrage: String,
    /// Server key.
    pub server: String,
    /// Session of the request (section 14.3); `None` for a request of `brain_mensch` outside of every session.
    pub sitzung: Option<String>,
    /// Tool name.
    pub werkzeug: String,
    /// The preview of the hub, or `None`.
    pub vorschau: Option<String>,
    /// sha256 of the preview, or `None`.
    pub vorschau_sha256: Option<String>,
    /// `digest` of the call.
    pub digest: String,
    /// End of the deadline for the decision.
    pub frist_bis_ms: i64,
    /// The class of the tool (section 21): what the release view shows besides target, action and data.
    pub klasse: einstellungen::Klasse,
}

/// The fields that version 2 adds to the answers of `mcp.anfragen`, `mcp.stand` and `mcp.einloesen` (version 2, section 4.3,
/// "Antworten fuer das Tor"). Only a request of `brain_mensch` carries them, so the answers of version 1 stay byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zusatz {
    /// The deciding human, `None` while nobody released.
    pub entscheidend: Option<String>,
    /// The first person with four eyes; this build has no four eyes, so always `None`.
    pub mitentscheidend: Option<String>,
    /// Tool name.
    pub werkzeug: String,
    /// Whether only another person than the asking one may release.
    pub zweite_person: bool,
}

impl Zusatz {
    fn einfuegen(zusatz: Option<&Self>, mut wert: Value) -> Value {
        if let (Some(z), Some(o)) = (zusatz, wert.as_object_mut()) {
            o.insert("entscheidend".to_owned(), json!(z.entscheidend));
            o.insert("mitentscheidend".to_owned(), json!(z.mitentscheidend));
            o.insert("werkzeug".to_owned(), json!(z.werkzeug));
            o.insert("zweite_person".to_owned(), json!(z.zweite_person));
        }
        wert
    }
}

/// `wert` with the field `schein` of section 20, when there is a slip.
fn mit_schein(schein: Option<&Value>, mut wert: Value) -> Value {
    if let (Some(s), Some(o)) = (schein, wert.as_object_mut()) {
        o.insert("schein".to_owned(), s.clone());
    }
    wert
}

/// The answer of one event (section 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Antwort {
    /// `sitzung.starten`: the session is started.
    Gestartet {
        /// Session identifier.
        sitzung: String,
        /// Route key.
        route: String,
        /// Kind of the route.
        route_art: Routenart,
    },
    /// `mcp.anfragen`: the tool only reads.
    Lesend,
    /// `mcp.anfragen`: the option is off; the hub may run the call.
    OhneFreigabe {
        /// Request identifier.
        anfrage: String,
        /// `digest` of the call.
        digest: String,
        /// The fields of version 2 (only `brain_mensch`).
        zusatz: Option<Zusatz>,
    },
    /// `mcp.anfragen`: the request waits for a human.
    Offen {
        /// Request identifier.
        anfrage: String,
        /// `digest` of the call.
        digest: String,
        /// End of the deadline.
        frist_bis_ms: i64,
        /// sha256 of the preview, or `None`.
        vorschau_sha256: Option<String>,
        /// The fields of version 2 (only `brain_mensch`).
        zusatz: Option<Zusatz>,
    },
    /// `mcp.entscheiden`: released.
    Erteilt {
        /// Request identifier.
        anfrage: String,
        /// End of the redeem deadline.
        einloesen_bis_ms: i64,
    },
    /// `mcp.entscheiden`: refused.
    Abgelehnt {
        /// Request identifier.
        anfrage: String,
    },
    /// `mcp.einloesen`: the hub may run the call, exactly once.
    Eingeloest {
        /// Request identifier.
        anfrage: String,
        /// `digest` of the call.
        digest: String,
        /// The signed slip for the holder (section 20), `None` without the key of the point or without a session.
        schein: Option<Value>,
        /// The fields of version 2 (only `brain_mensch`).
        zusatz: Option<Zusatz>,
    },
    /// `mcp.offene`: the open requests, by number.
    Offene(Vec<Offen>),
    /// `mcp.stand`: the state of a request.
    Stand {
        /// Request identifier.
        anfrage: String,
        /// State after the deadline work of stage 1.
        zustand: Anfragezustand,
        /// End of the running deadline; `None` in the end states.
        frist_bis_ms: Option<i64>,
        /// The fields of version 2 (only `brain_mensch`).
        zusatz: Option<Zusatz>,
    },
    /// `ablauf.pruefen`: the number of requests that ran out in this event.
    Geprueft {
        /// Number of expired requests.
        abgelaufen: u64,
    },
    /// `person.pseudonym`: the pseudonym of the person (section 14.4).
    Pseudonym {
        /// The pseudonym `ps_<32 hex>`.
        pseudonym: String,
    },
    /// `worker.anfordern`: the worker may start (sections 14.5 and 15.3), bound by a single-use promise.
    Frei {
        /// The session of the orchestrator.
        sitzung: String,
        /// The promise `zs-<laden_ms>-<n>` the start of the worker must name.
        zusage: String,
        /// The end of the deadline of the promise.
        zusage_bis_ms: i64,
    },
    /// `entwurf.abnehmen`: a human accepted the result with this sha256 (section 17).
    Abgenommen {
        /// sha256 of the result.
        inhalt: String,
    },
    /// `einsicht.anfragen` with the rule `rolle`, or `antrag.ergebnis`: the person may see the month of the source; the shell
    /// adds the lines after the line `protokoll.einsicht` is written (version 2, section 13).
    EinsichtErlaubt {
        /// The request, `None` without one (rule `rolle`).
        antrag: Option<String>,
        /// The month `JJJJ-MM`.
        monat: String,
        /// The source.
        quelle: String,
    },
    /// `einsicht.anfragen` with the rule `rolle-vier-augen`: a request waits for a second person.
    AntragOffen {
        /// The request `an-<laden_ms>-<n>`.
        antrag: String,
        /// End of the deadline of the confirmation.
        frist_bis_ms: i64,
    },
    /// `antrag.bestaetigen` of a look: confirmed, without the lines; the requester picks up until the end.
    Bestaetigt {
        /// The request.
        antrag: String,
        /// End of the pick-up deadline.
        abholen_bis_ms: i64,
    },
    /// `antrag.offene`: the open requests, by number.
    Antraege(Vec<AntragEintrag>),
    /// `pflicht.aendern` (tightening) or `antrag.bestaetigen` of a duty: the duty has the new value (version 2, section 4.5).
    Geaendert {
        /// The request of a loosening, `None` for a tightening.
        antrag: Option<String>,
        /// Name of the duty.
        pflicht: String,
        /// The new value.
        wert: bool,
    },
    /// `hersteller.gewaehren`: the access is active (version 2, section 4.1).
    Gewaehrt {
        /// The access `hz-<laden_ms>-<n>`.
        zugang: String,
        /// Its end, `None` without a deadline.
        bis_ms: Option<i64>,
    },
    /// `hersteller.beenden`: the access is ended.
    Beendet {
        /// The access.
        zugang: String,
    },
    /// `hersteller.zugriff`: the request of the maker is allowed and stands in the chain.
    Erlaubt {
        /// The access.
        zugang: String,
        /// Its end, `None` without a deadline.
        bis_ms: Option<i64>,
    },
    /// A refusal with its code.
    Nein(Code),
}

impl Antwort {
    /// True for every answer except a refusal.
    #[must_use]
    pub fn ok(&self) -> bool {
        !matches!(self, Self::Nein(_))
    }

    /// The answer as JSON value, as the shell sends it (in RFC 8785).
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per answer of section 4")]
    pub fn json(&self) -> Value {
        match self {
            Self::Gestartet {
                sitzung,
                route,
                route_art,
            } => {
                json!({"ok": true, "ergebnis": "gestartet", "sitzung": sitzung, "route": route, "route_art": route_art.kennung()})
            }
            Self::Lesend => json!({"ok": true, "ergebnis": "lesend"}),
            Self::OhneFreigabe {
                anfrage,
                digest,
                zusatz,
            } => Zusatz::einfuegen(
                zusatz.as_ref(),
                json!({"ok": true, "ergebnis": "ohne_freigabe", "anfrage": anfrage, "digest": digest}),
            ),
            Self::Offen {
                anfrage,
                digest,
                frist_bis_ms,
                vorschau_sha256,
                zusatz,
            } => Zusatz::einfuegen(
                zusatz.as_ref(),
                json!({"ok": true, "ergebnis": "offen", "anfrage": anfrage, "digest": digest, "frist_bis_ms": frist_bis_ms, "vorschau_sha256": vorschau_sha256}),
            ),
            Self::Erteilt {
                anfrage,
                einloesen_bis_ms,
            } => {
                json!({"ok": true, "ergebnis": "erteilt", "anfrage": anfrage, "einloesen_bis_ms": einloesen_bis_ms})
            }
            Self::Abgelehnt { anfrage } => {
                json!({"ok": true, "ergebnis": "abgelehnt", "anfrage": anfrage})
            }
            Self::Eingeloest {
                anfrage,
                digest,
                schein,
                zusatz,
            } => Zusatz::einfuegen(
                zusatz.as_ref(),
                mit_schein(
                    schein.as_ref(),
                    json!({"ok": true, "ergebnis": "eingeloest", "anfrage": anfrage, "digest": digest}),
                ),
            ),
            Self::Offene(liste) => {
                let offene: Vec<Value> = liste
                    .iter()
                    .map(|o| json!({"anfrage": o.anfrage, "server": o.server, "sitzung": o.sitzung, "werkzeug": o.werkzeug, "vorschau": o.vorschau, "vorschau_sha256": o.vorschau_sha256, "digest": o.digest, "frist_bis_ms": o.frist_bis_ms, "klasse": o.klasse.text()}))
                    .collect();
                json!({"ok": true, "ergebnis": "offene", "offene": offene})
            }
            Self::Stand {
                anfrage,
                zustand,
                frist_bis_ms,
                zusatz,
            } => Zusatz::einfuegen(
                zusatz.as_ref(),
                json!({"ok": true, "ergebnis": "stand", "anfrage": anfrage, "zustand": zustand.text(), "frist_bis_ms": frist_bis_ms}),
            ),
            Self::Geprueft { abgelaufen } => {
                json!({"ok": true, "ergebnis": "geprueft", "abgelaufen": abgelaufen})
            }
            Self::Pseudonym { pseudonym } => {
                json!({"ok": true, "ergebnis": "pseudonym", "pseudonym": pseudonym})
            }
            Self::Frei {
                sitzung,
                zusage,
                zusage_bis_ms,
            } => json!({
                "ok": true, "ergebnis": "frei", "sitzung": sitzung, "zusage": zusage, "zusage_bis_ms": zusage_bis_ms,
            }),
            Self::Abgenommen { inhalt } => {
                json!({"ok": true, "ergebnis": "abgenommen", "inhalt": inhalt})
            }
            Self::EinsichtErlaubt {
                antrag,
                monat,
                quelle,
            } => json!({
                "ok": true, "ergebnis": "einsicht_erlaubt", "antrag": antrag, "monat": monat, "quelle": quelle,
            }),
            Self::AntragOffen {
                antrag,
                frist_bis_ms,
            } => {
                json!({"ok": true, "ergebnis": "antrag_offen", "antrag": antrag, "frist_bis_ms": frist_bis_ms})
            }
            Self::Bestaetigt {
                antrag,
                abholen_bis_ms,
            } => json!({
                "ok": true, "ergebnis": "bestaetigt", "antrag": antrag, "abholen_bis_ms": abholen_bis_ms,
            }),
            Self::Antraege(liste) => antraege_json(liste),
            Self::Geaendert {
                antrag,
                pflicht,
                wert,
            } => json!({
                "ok": true, "ergebnis": "geaendert", "antrag": antrag, "pflicht": pflicht, "wert": wert,
            }),
            Self::Gewaehrt { zugang, bis_ms } => {
                json!({"ok": true, "ergebnis": "gewaehrt", "zugang": zugang, "bis_ms": bis_ms})
            }
            Self::Beendet { zugang } => {
                json!({"ok": true, "ergebnis": "beendet", "zugang": zugang})
            }
            Self::Erlaubt { zugang, bis_ms } => {
                json!({"ok": true, "ergebnis": "erlaubt", "zugang": zugang, "bis_ms": bis_ms})
            }
            Self::Nein(code) => json!({"ok": false, "code": code.code(), "grund": code.grund()}),
        }
    }
}

/// The answer `antraege`: the requests in their order.
fn antraege_json(liste: &[AntragEintrag]) -> Value {
    let antraege: Vec<Value> = liste.iter().map(AntragEintrag::json).collect();
    json!({"ok": true, "ergebnis": "antraege", "antraege": antraege})
}

/// The result of one event: the new state, the answer, the lines and the effective time (section 5).
#[derive(Debug, Clone)]
pub struct Ergebnis {
    /// The new state; the shell takes it only after the lines are written (E2).
    pub zustand: Zustand,
    /// The answer.
    pub antwort: Antwort,
    /// The lines of the event in their order (section 7.4): first the expiries, then the line of the operation.
    pub zeilen: Vec<Protokollzeile>,
    /// The effective time: the highest time seen, which is also `zeit` of every line. For a refusal of stage 0
    /// (no line, no change) it is the highest time of the unchanged state.
    pub zeit_ms: i64,
    /// The new rule file of the level `firma` in RFC 8785 after an effective change of a duty (version 2, section 4.5): the
    /// shell writes it after the line `regel.geaendert`. `None` for every other event.
    pub datei: Option<String>,
}

impl Ergebnis {
    /// The lines of the event as one sequence of texts after `vorher` (see [`verketten`]).
    ///
    /// # Errors
    /// `zeit_ungueltig` when a time lies outside of 1970 up to 9999.
    pub fn zeilen_texte(&self, vorher: &str) -> Result<Vec<String>, formate::kette::Fehler> {
        verketten(&self.zeilen, vorher, self.zeit_ms)
    }
}

/// Checks the settings file and builds a fresh state: no session, no request, the counter at 0 and the highest
/// time at `laden_ms`. It writes no line.
///
/// # Errors
/// `stelle.zeit_ungueltig` when `laden_ms` lies outside of 0 up to [`ZEIT_MAX`]; otherwise the `einst.*` code of
/// the first violated stage of the settings.
pub fn laden(
    einstellungen: &[u8],
    laden_ms: i64,
    pruefer: Box<dyn Nachweispruefer>,
) -> Result<Zustand, Code> {
    if !(0..=ZEIT_MAX).contains(&laden_ms) {
        return Err(Code::ZeitUngueltig);
    }
    Ok(Zustand {
        einstellungen: einstellungen::lesen(einstellungen)?,
        pruefer: Arc::from(pruefer),
        pruefer_bm: None,
        personen: None,
        schein: None,
        worker: None,
        modellklassen: Ok(Vec::new()),
        routenfreigaben: Ok(None),
        sitzungen: BTreeMap::new(),
        anfragen: BTreeMap::new(),
        zaehler: 0,
        zusagen: BTreeMap::new(),
        zusage_zaehler: 0,
        pseudonym_fenster: (0, 0),
        nonces: BTreeMap::new(),
        handeln_fenster: (0, 0),
        rollen: Rollen::keine(),
        einsicht: EinsichtRegeln::default(),
        antraege: BTreeMap::new(),
        antrag_zaehler: 0,
        pflicht_antraege: BTreeMap::new(),
        regeldatei: None,
        hersteller: HerstellerRegeln::default(),
        zugaenge: BTreeMap::new(),
        zugang_zaehler: 0,
        laden_ms,
        zeit_max: laden_ms,
        kette_ms: 0,
    })
}
