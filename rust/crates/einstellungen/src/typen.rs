use crate::effort::EffortGrenze;
use crate::schreiben::{Ort, Schreibregel, Vorbelegung};
use crate::sortierung::LlmSortierung;

/// The kind of a route. `cloud` sends data to a cloud service; `lokal` keeps it on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Routenart {
    /// A cloud route.
    Cloud,
    /// A local route.
    Lokal,
}

impl Routenart {
    /// The word of the file: `cloud` or `lokal`.
    #[must_use]
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Cloud => "cloud",
            Self::Lokal => "lokal",
        }
    }
}

/// The level of an entry of `leseklassen` (contract 2, version 3): whom the class holds for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Leseebene {
    /// `nutzer`: one person, named by a pseudonym.
    Nutzer,
    /// `gruppe`: a group, named by its key.
    Gruppe,
}

impl Leseebene {
    /// The word of the file: `nutzer` or `gruppe`.
    #[must_use]
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Nutzer => "nutzer",
            Self::Gruppe => "gruppe",
        }
    }

    /// The level of a word of the file; `None` for every other text, with no case folding.
    #[must_use]
    pub fn aus_wert(wert: &str) -> Option<Self> {
        match wert {
            "nutzer" => Some(Self::Nutzer),
            "gruppe" => Some(Self::Gruppe),
            _ => None,
        }
    }
}

/// One entry of `leseklassen` (contract 2, version 3): the highest class a person or a group may read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leseklasse {
    pub(crate) ebene: Leseebene,
    pub(crate) wer: String,
    pub(crate) klasse: String,
}

impl Leseklasse {
    /// Whom the class holds for: a person or a group.
    #[must_use]
    pub fn ebene(&self) -> Leseebene {
        self.ebene
    }

    /// The pseudonym of the person (level `nutzer`, never an account) or the key of the group.
    #[must_use]
    pub fn wer(&self) -> &str {
        &self.wer
    }

    /// The highest class the person or group may read, as named in `klassen`.
    #[must_use]
    pub fn klasse(&self) -> &str {
        &self.klasse
    }
}

/// A role of a person (contract 2, version 3, field `rollen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Rolle {
    /// `admin`: changes the company and group levels.
    Admin,
    /// `einsicht`: may look into the log.
    Einsicht,
}

impl Rolle {
    /// The word of the file: `admin` or `einsicht`.
    #[must_use]
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Einsicht => "einsicht",
        }
    }

    /// The role of a word of the file; `None` for every other text, with no case folding.
    #[must_use]
    pub fn aus_wert(wert: &str) -> Option<Self> {
        match wert {
            "admin" => Some(Self::Admin),
            "einsicht" => Some(Self::Einsicht),
            _ => None,
        }
    }
}

/// One entry of `rollen` (contract 2, version 3): a person and the roles she holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rollenzeile {
    pub(crate) pseudonym: String,
    pub(crate) rollen: Vec<Rolle>,
}

impl Rollenzeile {
    /// The pseudonym of the person, never an account.
    #[must_use]
    pub fn pseudonym(&self) -> &str {
        &self.pseudonym
    }

    /// The roles of the person, in the order of the file: one or two, without a duplicate.
    #[must_use]
    pub fn rollen(&self) -> &[Rolle] {
        &self.rollen
    }
}

/// One entry of `gruppen` (contract 2, version 3): a group and its members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gruppe {
    pub(crate) schluessel: String,
    pub(crate) mitglieder: Vec<String>,
}

impl Gruppe {
    /// The key of the group.
    #[must_use]
    pub fn schluessel(&self) -> &str {
        &self.schluessel
    }

    /// The pseudonyms of the members, in the order of the file.
    #[must_use]
    pub fn mitglieder(&self) -> &[String] {
        &self.mitglieder
    }
}

/// The scheme of the target of a local route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schema {
    /// `http`, allowed only for `127.0.0.1`.
    Http,
    /// `https`.
    Https,
}

/// The target of a local route (version 2): scheme, host, port and path of the model base address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    pub(crate) schema: Schema,
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) pfad: String,
}

impl Ziel {
    /// The scheme.
    #[must_use]
    pub fn schema(&self) -> Schema {
        self.schema
    }

    /// The host as written: a name or an IPv4 address.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port, 1 to 65535.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The path, ending in `/v1`.
    #[must_use]
    pub fn pfad(&self) -> &str {
        &self.pfad
    }

    /// Whether the host is an IPv4 address and not a name (digits and dots only; the form is checked at reading).
    pub(crate) fn ist_adresse(&self) -> bool {
        self.host.bytes().all(|c| c.is_ascii_digit() || c == b'.')
    }
}

/// The access kind of a network target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zugriff {
    /// `verbinden`: a TCP tunnel without inspection.
    Verbinden,
    /// `http-lesen`: `GET` and `HEAD` over plain HTTP.
    HttpLesen,
    /// `kopf-einsetzen`: TLS ended by the model path, only the listed paths pass.
    KopfEinsetzen,
}

impl Zugriff {
    /// The word of the file.
    #[must_use]
    pub fn kennung(self) -> &'static str {
        match self {
            Self::Verbinden => "verbinden",
            Self::HttpLesen => "http-lesen",
            Self::KopfEinsetzen => "kopf-einsetzen",
        }
    }
}

/// One allowed pair of method and path pattern at a target with `kopf-einsetzen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PfadRegel {
    pub(crate) methode: String,
    pub(crate) pfad: String,
}

impl PfadRegel {
    /// The method in capitals, such as `GET`.
    #[must_use]
    pub fn methode(&self) -> &str {
        &self.methode
    }

    /// The path pattern; it ends in `/*` when it covers everything below.
    #[must_use]
    pub fn pfad(&self) -> &str {
        &self.pfad
    }
}

/// One network target of a route (version 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Netzziel {
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) zugriff: Zugriff,
    pub(crate) schluessel: bool,
    pub(crate) pfade: Vec<PfadRegel>,
    pub(crate) unterdomaene: bool,
}

impl Netzziel {
    /// The host as written; with the prefix `*.` in the subdomain form.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port, 1 to 65535.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The access kind.
    #[must_use]
    pub fn zugriff(&self) -> Zugriff {
        self.zugriff
    }

    /// Whether the key of the route is bound to this target; `false` unless the kind is `kopf-einsetzen`.
    #[must_use]
    pub fn schluessel(&self) -> bool {
        self.schluessel
    }

    /// The allowed method and path pairs; empty unless the kind is `kopf-einsetzen`.
    #[must_use]
    pub fn pfade(&self) -> &[PfadRegel] {
        &self.pfade
    }

    /// Whether the host is in the subdomain form `*.name`.
    #[must_use]
    pub fn ist_unterdomaene(&self) -> bool {
        self.unterdomaene
    }
}

/// One route: its key, its kind and the highest data class it may see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub(crate) schluessel: String,
    pub(crate) art: Routenart,
    pub(crate) klasse: String,
    pub(crate) rang: usize,
    pub(crate) ziel: Option<Ziel>,
    pub(crate) modell: Option<String>,
    pub(crate) netzziele: Vec<Netzziel>,
    pub(crate) eingeschraenktes_token: bool,
    pub(crate) ziel_oeffentlich: bool,
    pub(crate) protokoll_pfad_voll: bool,
}

impl Route {
    /// The key of the route.
    #[must_use]
    pub fn schluessel(&self) -> &str {
        &self.schluessel
    }

    /// The kind of the route.
    #[must_use]
    pub fn art(&self) -> Routenart {
        self.art
    }

    /// The highest data class the route may see, as named in `klassen`.
    #[must_use]
    pub fn klasse(&self) -> &str {
        &self.klasse
    }

    /// The position of the class of the route in `klassen`; the lowest class is at position 0.
    #[must_use]
    pub fn rang(&self) -> usize {
        self.rang
    }

    /// The target of a local route; `None` in version 1 and at a cloud route.
    #[must_use]
    pub fn ziel(&self) -> Option<&Ziel> {
        self.ziel.as_ref()
    }

    /// The model of the route: optional at every route. At a local route without one the model comes from the start
    /// (contract 2, stage 18); with one it is the only model the start may name.
    #[must_use]
    pub fn modell(&self) -> Option<&str> {
        self.modell.as_deref()
    }

    /// The network targets; empty in version 1 and at a local route.
    #[must_use]
    pub fn netzziele(&self) -> &[Netzziel] {
        &self.netzziele
    }

    /// The admin switch `eingeschraenktes_token` (addendum Business): `true` means the holder puts the restricted token of
    /// the admins into the targets of this route with `schluessel: true`, never the token of the device login. `false` when
    /// the field is absent and in version 1. A route with `true` has at least one such target (stage 37).
    #[must_use]
    pub fn eingeschraenktes_token(&self) -> bool {
        self.eingeschraenktes_token
    }

    /// The admin switch `ziel_oeffentlich` (contract 2, version 3): `true` means the model path may connect the target of this
    /// local route although its name resolves to a public address. `false` when the field is absent and in versions 1 and 2.
    /// A route with `true` is local and has a target with a name (stage 40).
    #[must_use]
    pub fn ziel_oeffentlich(&self) -> bool {
        self.ziel_oeffentlich
    }

    /// The admin switch `protokoll_pfad_voll` (contract 2, version 3): `true` means the start hands the model path of a session
    /// on this route the option `--protokoll-pfad-voll`, so the field `pfad` of its log line carries the whole path within the
    /// limits of contract 8. `false` when the field is absent and in versions 1 and 2. Valid at every route.
    #[must_use]
    pub fn protokoll_pfad_voll(&self) -> bool {
        self.protokoll_pfad_voll
    }
}

/// One customer with the routes that may and may not see the customer's data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kunde {
    pub(crate) schluessel: String,
    pub(crate) erlaubt: Vec<String>,
    pub(crate) verboten: Vec<String>,
}

impl Kunde {
    /// The key of the customer.
    #[must_use]
    pub fn schluessel(&self) -> &str {
        &self.schluessel
    }

    /// The keys of the routes that may see the customer's data; empty when the field is absent.
    #[must_use]
    pub fn erlaubt(&self) -> &[String] {
        &self.erlaubt
    }

    /// The keys of the routes that may not see the customer's data; they win over `erlaubt`.
    #[must_use]
    pub fn verboten(&self) -> &[String] {
        &self.verboten
    }
}

/// One release of a cloud route for a customer's data, as switched by an administrator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Freigabe {
    pub(crate) route: String,
    pub(crate) kunde: String,
}

impl Freigabe {
    /// The key of the cloud route.
    #[must_use]
    pub fn route(&self) -> &str {
        &self.route
    }

    /// The key of the customer.
    #[must_use]
    pub fn kunde(&self) -> &str {
        &self.kunde
    }
}

/// The rule "customer data never to the cloud" with its releases. The value `vorgabe` is always `nie`
/// in fassung 1, so it is not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KundendatenAnCloud {
    pub(crate) freigaben: Vec<Freigabe>,
}

impl KundendatenAnCloud {
    /// The releases of the required object `kundendaten_an_cloud`.
    #[must_use]
    pub fn freigaben(&self) -> &[Freigabe] {
        &self.freigaben
    }
}

/// A kind of tool that the Copilot CLI may run without asking, in a run inside the enclosure (contract 2,
/// block `harness`). The set is closed: no other value exists, so no value can mean "allow everything".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Werkzeug {
    /// `shell`
    Shell,
    /// `write`
    Write,
    /// `such-mcp`
    SuchMcp,
}

impl Werkzeug {
    /// The value of the file, which is also the argument of `--allow-tool`.
    #[must_use]
    pub fn wert(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::Write => "write",
            Self::SuchMcp => "such-mcp",
        }
    }

    /// The tool kind of a value of the file; `None` for every other text, with no case folding.
    #[must_use]
    pub fn aus_wert(wert: &str) -> Option<Self> {
        match wert {
            "shell" => Some(Self::Shell),
            "write" => Some(Self::Write),
            "such-mcp" => Some(Self::SuchMcp),
            _ => None,
        }
    }
}

/// One server of the block `mcp` (contract 2, version 2): which of its tools read, which write, and the
/// release rule for its write calls. Contract 6 reads this view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub(crate) name: String,
    pub(crate) lesen: Vec<String>,
    pub(crate) schreiben: Vec<String>,
    pub(crate) umkehrbar: Vec<String>,
    pub(crate) freigabe: bool,
    pub(crate) frist_ms: u64,
    pub(crate) einloesefrist_ms: u64,
    pub(crate) review_by: Option<(String, u64)>,
    pub(crate) inventar_freigegeben: bool,
}

impl McpServer {
    /// The key of the server in the block `mcp`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The tools that only read, in the order of the file.
    #[must_use]
    pub fn lesen(&self) -> &[String] {
        &self.lesen
    }

    /// The tools that write, in the order of the file.
    #[must_use]
    pub fn schreiben(&self) -> &[String] {
        &self.schreiben
    }

    /// The tools whose effect can be undone (addendum 18.12.2026), in the order of the file; empty when absent.
    #[must_use]
    pub fn umkehrbar(&self) -> &[String] {
        &self.umkehrbar
    }

    /// The review date `review_by` as written in the file (`JJJJ-MM-TT`): the last day on which the server holds.
    #[must_use]
    pub fn review_by(&self) -> Option<&str> {
        self.review_by.as_ref().map(|(text, _)| text.as_str())
    }

    /// The start of the day after `review_by` in milliseconds since 1970-01-01 00:00:00 UTC: from this instant on
    /// the server is locked. `None` without the field (no lock).
    #[must_use]
    pub fn gesperrt_ab_ms(&self) -> Option<u64> {
        self.review_by.as_ref().map(|(_, ms)| *ms)
    }

    /// Whether an admin released the inventory of this server (addendum 18.12.2026): `false` when absent. Without it no
    /// call of the server reaches its backend (contract 6).
    #[must_use]
    pub fn inventar_freigegeben(&self) -> bool {
        self.inventar_freigegeben
    }

    /// Whether each write call needs a release: `freigabe` of the file, `true` when absent.
    #[must_use]
    pub fn freigabe(&self) -> bool {
        self.freigabe
    }

    /// The longest deadline for the decision of a person in milliseconds: 60000 when absent.
    #[must_use]
    pub fn frist_ms(&self) -> u64 {
        self.frist_ms
    }

    /// The deadline to redeem a release in milliseconds: 300000 when absent.
    #[must_use]
    pub fn einloesefrist_ms(&self) -> u64 {
        self.einloesefrist_ms
    }
}

/// The typed view of a settings file that passed all stages of contract 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Einstellungen {
    pub(crate) fassung: u8,
    pub(crate) klassen: Vec<String>,
    pub(crate) vorgabe_rang: usize,
    pub(crate) routen: Vec<Route>,
    pub(crate) kunden: Vec<Kunde>,
    pub(crate) kundendaten_an_cloud: KundendatenAnCloud,
    pub(crate) copilot_ohne_rueckfrage: Vec<Werkzeug>,
    pub(crate) mcp: Vec<McpServer>,
    pub(crate) effort: Vec<EffortGrenze>,
    pub(crate) leseklassen: Vec<Leseklasse>,
    pub(crate) herabstufen: bool,
    pub(crate) geteilte_raeume: bool,
    pub(crate) strenge_klassen: Vec<String>,
    pub(crate) rollen: Vec<Rollenzeile>,
    pub(crate) gruppen: Vec<Gruppe>,
    pub(crate) llm_sortierung: Option<LlmSortierung>,
    pub(crate) vorbelegung_mensch: Vorbelegung,
    pub(crate) schreibregeln: Vec<Schreibregel>,
    pub(crate) orte: Vec<Ort>,
    pub(crate) harness_block: bool,
}

impl Einstellungen {
    /// Whether the file has the block `harness` (version 2 or newer). With it, "Lauf starten" starts under Linux only a
    /// harness the block names, as long as the tool cell has forbidden places (contract 2, section "Fassung 2: Block
    /// `harness`", lock of the read tool; decision of the orchestrator, 18.12.2026). Without it nothing changes.
    #[must_use]
    pub fn harness_block(&self) -> bool {
        self.harness_block
    }

    /// All servers of the block `mcp`, in the order of the file. Empty when the block is absent or the file
    /// has version 1: no server is released (fail closed).
    #[must_use]
    pub fn mcp(&self) -> &[McpServer] {
        &self.mcp
    }

    /// The server with the given key. `None` when the block or the server is absent: no server is released.
    #[must_use]
    pub fn mcp_server(&self, name: &str) -> Option<&McpServer> {
        self.mcp.iter().find(|server| server.name == name)
    }

    /// The entries of `leseklassen` (contract 2, version 3), in the order of the file. Empty when the field is absent, the list
    /// is empty or the file has version 1 or 2: nobody has a reading class (fail closed).
    #[must_use]
    pub fn leseklassen(&self) -> &[Leseklasse] {
        &self.leseklassen
    }

    /// The option "LLM-Sortierung" of the field `llm_sortierung` (contract 2, version 3, addendum 18.12.2026). `None` when the
    /// field is absent and in versions 1 and 2: the search keeps the order of the mix. A field with `an: false` is off as well.
    #[must_use]
    pub fn llm_sortierung(&self) -> Option<&LlmSortierung> {
        self.llm_sortierung.as_ref()
    }

    /// `vorbelegung_mensch` of the block `schreiben` (contract 2, version 3, addendum 17.12.2026). [`Vorbelegung::Auto`] when
    /// the block or the field is absent and in versions 1 and 2, as the write gate takes a missing block.
    #[must_use]
    pub fn vorbelegung_mensch(&self) -> Vorbelegung {
        self.vorbelegung_mensch
    }

    /// The rules of the admins of the block `schreiben` (contract 2, version 3, addendum 17.12.2026), in the order of the file.
    /// Empty when the block or the list is absent and in versions 1 and 2: no rule raises a class.
    #[must_use]
    pub fn schreibregeln(&self) -> &[Schreibregel] {
        &self.schreibregeln
    }

    /// The entries of `orte` (contract 2, version 3, addendum 17.12.2026), in the order of the file. Empty when the list is
    /// absent and in versions 1 and 2: no place has a class.
    #[must_use]
    pub fn orte(&self) -> &[Ort] {
        &self.orte
    }

    /// The class of the place of `pfad` in `raum`: the highest class of all entries of `orte` that hold the path, or `None`.
    #[must_use]
    pub fn ortsklasse(&self, raum: &str, pfad: &str) -> Option<&str> {
        crate::schreiben::ortsklasse(&self.orte, raum, pfad).map(Ort::klasse)
    }

    /// The switch "Herabstufen" of the field `herabstufen` (contract 2, version 3): `true` only when the file says `an: true`.
    /// `false` when the field is absent and in versions 1 and 2.
    #[must_use]
    pub fn herabstufen_an(&self) -> bool {
        self.herabstufen
    }

    /// The switch of the field `geteilte_raeume` (contract 2, version 3, addendum 21.12.2026): `true` only when the file says
    /// `an: true`. `false` when the field is absent and in versions 1 and 2.
    #[must_use]
    pub fn geteilte_raeume_an(&self) -> bool {
        self.geteilte_raeume
    }

    /// The classes of the field `strenge_klassen` (contract 2, version 3, addendum 18.12.2026), in the order of the file: a
    /// unit of such a class goes only to a route of exactly this class (rule D17 of the data gate). Empty when the field is
    /// absent and in versions 1 and 2.
    #[must_use]
    pub fn strenge_klassen(&self) -> &[String] {
        &self.strenge_klassen
    }

    /// The entries of `rollen` (contract 2, version 3), in the order of the file. Empty when the field is absent or the file has
    /// version 1 or 2: nobody has a role (fail closed).
    #[must_use]
    pub fn rollen(&self) -> &[Rollenzeile] {
        &self.rollen
    }

    /// True if the person holds the role. A pseudonym that the file does not name holds none.
    #[must_use]
    pub fn hat_rolle(&self, pseudonym: &str, rolle: Rolle) -> bool {
        self.rollen
            .iter()
            .any(|z| z.pseudonym == pseudonym && z.rollen.contains(&rolle))
    }

    /// True if the person holds the role `admin`.
    #[must_use]
    pub fn ist_admin(&self, pseudonym: &str) -> bool {
        self.hat_rolle(pseudonym, Rolle::Admin)
    }

    /// The pseudonyms with the role `admin`, in the order of the file. Empty without the field `rollen`.
    #[must_use]
    pub fn admins(&self) -> Vec<&str> {
        self.rollen
            .iter()
            .filter(|z| z.rollen.contains(&Rolle::Admin))
            .map(|z| z.pseudonym.as_str())
            .collect()
    }

    /// The entries of `gruppen` (contract 2, version 3), in the order of the file. Empty when the field is absent or the file
    /// has version 1 or 2: there is no group (fail closed).
    #[must_use]
    pub fn gruppen(&self) -> &[Gruppe] {
        &self.gruppen
    }

    /// The keys of the groups that name the pseudonym as a member, in the order of the file. At most one, because a person
    /// stands in at most one group (stage 45). Empty for a pseudonym that no group names.
    #[must_use]
    pub fn gruppen_von(&self, pseudonym: &str) -> Vec<&str> {
        self.gruppen
            .iter()
            .filter(|g| g.mitglieder.iter().any(|m| m == pseudonym))
            .map(|g| g.schluessel.as_str())
            .collect()
    }

    /// The version of the file: 1, 2 or 3.
    #[must_use]
    pub fn fassung(&self) -> u8 {
        self.fassung
    }

    /// The data classes, the lowest first. The last one is the highest class, which counts as customer data.
    #[must_use]
    pub fn klassen(&self) -> &[String] {
        &self.klassen
    }

    /// The class of a unit without a class: the stated `vorgabestufe`, or the highest class if the field is absent.
    #[must_use]
    pub fn vorgabestufe(&self) -> &str {
        self.klassen
            .get(self.vorgabe_rang)
            .map_or("", String::as_str)
    }

    /// The position of the class of a unit without a class in `klassen`.
    #[must_use]
    pub fn vorgabestufe_rang(&self) -> usize {
        self.vorgabe_rang
    }

    /// The tool kinds that the Copilot CLI runs without asking, in the order of the file
    /// (`harness.copilot.werkzeuge_ohne_rueckfrage`). Empty when the block is absent or the list is empty:
    /// the question of the CLI stays.
    #[must_use]
    pub fn copilot_ohne_rueckfrage(&self) -> &[Werkzeug] {
        &self.copilot_ohne_rueckfrage
    }

    /// All routes, in the order of the file.
    #[must_use]
    pub fn routen(&self) -> &[Route] {
        &self.routen
    }

    /// The route with the given key, if the file has one.
    #[must_use]
    pub fn route(&self, schluessel: &str) -> Option<&Route> {
        self.routen
            .iter()
            .find(|route| route.schluessel == schluessel)
    }

    /// All customers, in the order of the file.
    #[must_use]
    pub fn kunden(&self) -> &[Kunde] {
        &self.kunden
    }

    /// The customer with the given key, if the file has one.
    #[must_use]
    pub fn kunde(&self, schluessel: &str) -> Option<&Kunde> {
        self.kunden
            .iter()
            .find(|kunde| kunde.schluessel == schluessel)
    }

    /// The rule "customer data never to the cloud" with its releases.
    #[must_use]
    pub fn kundendaten_an_cloud(&self) -> &KundendatenAnCloud {
        &self.kundendaten_an_cloud
    }
}
