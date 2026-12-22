//! The catalogue of the pilot (contract, section 15.1) and the check of a value against it (stage 7 of 15.4, the form
//! of `leseklassen` in 15.11).

use serde_json::{Map, Value};

/// The area of a key: page B72 (`nutzer`) or page B78 (`admin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bereich {
    /// Settings of the person.
    Nutzer,
    /// Settings that only admins change.
    Admin,
}

impl Bereich {
    /// The text of the area, as `bereich` of `EinstellungSetzen` carries it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Bereich::Nutzer => "nutzer",
            Bereich::Admin => "admin",
        }
    }
}

/// The kind of a place in the state (15.3): the company, a group or the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platz {
    /// The level `firma`.
    Firma,
    /// The level `gruppe <schluessel>`.
    Gruppe,
    /// The level of the person itself.
    Nutzer,
}

impl Platz {
    /// The text of the place as the audit line carries it in `ebene` (15.6).
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Platz::Firma => "firma",
            Platz::Gruppe => "gruppe",
            Platz::Nutzer => "nutzer",
        }
    }
}

/// The direction of a key (section 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Richtung {
    /// A free choice: the lowest level with a value counts.
    Frei,
    /// A list per class: the intersection of all levels.
    Schnitt,
    /// A switch: `true` only if no level says `false`.
    AusStrenger,
    /// Only the company sets it.
    NurFirma,
    /// No level sets it; the default always counts.
    Fest,
    /// A list of texts: the union of all levels, without doubles (gate 5.4, decision of the orchestrator E2 on G7, 04.12.2026).
    Vereinigung,
}

/// What a list per class holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    /// Names of harnesses.
    Harness,
    /// Names of models.
    Modell,
}

/// The type of a key (column "Typ" of 15.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typ {
    /// One of the given texts.
    Wahl(&'static [&'static str]),
    /// An integer from the first to the second number.
    Ganzzahl(i64, i64),
    /// A model name (`^[A-Za-z0-9._:/@+-]{1,128}$`).
    Modell,
    /// A truth value.
    Schalter,
    /// Object: class to list of at most 16 distinct elements.
    Klassenliste(Element),
    /// The list of the limits of the effort (contract 2, block `effort`).
    Grenzen,
    /// The list of 15.11.
    Leseklassen,
    /// The block list of the gate (15.15, gate 5.4): at most 256 distinct entries after [`ist_sperreintrag`].
    Sperrliste,
    /// The MCP servers of the gate (15.15, gate 5.4): at most 64 distinct keys after [`ist_kennung`].
    Serverliste,
    /// The prices per route and model (15.16, A85): `{}` or the closed form of [`preise_gut`].
    Preise,
    /// The data classes per provider and model (15.20, A194): at most 256 entries after [`modellklasse`], no pair twice.
    Modellklassen,
    /// The release of models per provider and model (15.25, A196 a): at most [`MODELLFREIGABE_MAX`] entries after
    /// [`freigabeeintrag`], no pair twice.
    Modellfreigabe,
    /// The budgets of the cost evaluation (15.18): at most 256 objects with exactly one of `projekt` or `kunde` (after
    /// [`ist_kennung`]) and `grenze` (an integer from 1 to [`GRENZE_MAX`]), no kind and identifier twice; see [`budgets_gut`].
    Budgets,
    /// The customer of each project (15.18): an object of at most 256 entries, project to customer, both after [`ist_kennung`].
    Kundenzuordnung,
    /// The check of the AI labelling per customer (15.19, A77): object customer to `{"an", "text", "orte"}`, see
    /// [`kennzeichnung_gut`].
    Kennzeichnung,
    /// The maintained fields of the inventory (15.19, A94): a list of entries, see [`pflege_gut`].
    Pflege,
    /// The purposes of a look into the chain (15.1.4): 1 to [`EINSICHT_ZWECKE_MAX`] distinct keys after [`ist_kennung`].
    Zwecke,
    /// The model stages of the company (15.22, A29, A87): at most 16 stages of at most 16 pairs of a route and a model, see
    /// [`stufen_gut`].
    Stufen,
}

/// The default of a key, as a value without a heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vorgabe {
    /// A text.
    Text(&'static str),
    /// An integer.
    Zahl(i64),
    /// `null`.
    Null,
    /// The empty object.
    Objekt,
    /// The empty list.
    Liste,
    /// `false` ("aus").
    Aus,
    /// `true` ("an"); only `kosten.mitschreiben` (15.16, A85), `optionen.inventar` and `export_tor.entwurf_sperrt` (15.19).
    An,
    /// A list of texts; only `einsicht.zwecke` (15.1.4).
    Texte(&'static [&'static str]),
}

impl Vorgabe {
    /// The default as a JSON value.
    #[must_use]
    pub fn wert(self) -> Value {
        match self {
            Vorgabe::Text(t) => Value::String(t.to_owned()),
            Vorgabe::Zahl(z) => Value::from(z),
            Vorgabe::Null => Value::Null,
            Vorgabe::Objekt => Value::Object(Map::new()),
            Vorgabe::Liste => Value::Array(Vec::new()),
            Vorgabe::Aus => Value::Bool(false),
            Vorgabe::An => Value::Bool(true),
            Vorgabe::Texte(t) => {
                Value::Array(t.iter().map(|x| Value::String((*x).to_owned())).collect())
            }
        }
    }
}

/// One line of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eintrag {
    /// The key.
    pub schluessel: &'static str,
    /// The area.
    pub bereich: Bereich,
    /// The places on which the key may stand (column "Ebenen").
    pub ebenen: &'static [Platz],
    /// The type.
    pub typ: Typ,
    /// The default.
    pub vorgabe: Vorgabe,
    /// The direction.
    pub richtung: Richtung,
}

impl Eintrag {
    /// `true` if the key may stand on a place of this kind.
    #[must_use]
    pub fn erlaubt_auf(&self, p: Platz) -> bool {
        self.ebenen.contains(&p)
    }
}

/// The harnesses of the pilot.
pub const HARNESSES: [&str; 4] = ["claude", "copilot", "pi", "opencode"];
/// The effort values per harness, word for word from the help of the programs (contract 2, block `effort`).
pub const EFFORTS: [(&str, &[&str]); 4] = [
    ("claude", &["low", "medium", "high", "xhigh", "max"]),
    (
        "copilot",
        &["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "pi",
        &["off", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "opencode",
        &["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
];
/// Every effort value of any harness, sorted.
pub const ALLE_EFFORTS: [&str; 8] = [
    "high", "low", "max", "medium", "minimal", "none", "off", "xhigh",
];
/// Most entries of `leseklassen` (15.11).
pub const LESEKLASSEN_MAX: usize = 4096;
/// Most entries of a list per class (15.1).
pub const KLASSENLISTE_MAX: usize = 16;
/// Most entries of `gruppennamen` (3.1).
pub const GRUPPENNAMEN_MAX: usize = 256;
/// Most characters of the display name of a group (3.1).
pub const GRUPPENNAME_MAX: usize = 64;
/// Most limits of the effort (15.1).
pub const GRENZEN_MAX: usize = 64;
/// Longest deadline of a release in milliseconds, 24 h (15.1.2, as contract 2).
pub const FRIST_MAX: i64 = 86_400_000;
/// Most entries of `gate.sperrliste`, on one level and in the rule file of the gate (gate 5.4).
pub const SPERRLISTE_MAX: usize = 256;
/// Most bytes of an entry of `gate.sperrliste` (gate 5.4).
pub const SPERREINTRAG_MAX: usize = 256;
/// Most entries of `gate.mcp` (gate 5.4).
pub const SERVER_MAX: usize = 64;
/// The key of the block list of the gate (15.15).
pub const GATE_SPERRLISTE: &str = "gate.sperrliste";
/// The key of the MCP servers of the gate (15.15).
pub const GATE_MCP: &str = "gate.mcp";
/// The key of the prices per route and model (15.16, A85).
pub const KOSTEN_PREISE: &str = "kosten.preise";
/// The key of the switch that writes the costs in money (15.16, A85).
pub const KOSTEN_MITSCHREIBEN: &str = "kosten.mitschreiben";
/// Most routes of `kosten.preise` (15.16).
pub const PREISROUTEN_MAX: usize = 64;
/// Most models of one route of `kosten.preise` (15.16).
pub const PREISMODELLE_MAX: usize = 16;
/// Largest price per token in 10^-`einheit` of the currency (15.16, as the registry of the gateway, contract 7 section 3).
pub const PREIS_MAX: i64 = 1_000_000;
/// Largest `einheit` (15.16, as the registry of the gateway).
pub const EINHEIT_MAX: i64 = 9;
/// The key of the data classes per provider and model (15.20, A194).
pub const MODELLKLASSEN: &str = "modellklassen";
/// Most entries of `modellklassen` on one level (15.20).
pub const MODELLKLASSEN_MAX: usize = 256;
/// The key of the model stages of the company (15.22, A29, A87).
pub const MODELLWAHL_STUFEN: &str = "modellwahl.stufen";
/// The key of the switch "Modellwahl nach Preis" (15.22, A87); default off.
pub const MODELLWAHL_NACH_PREIS: &str = "modellwahl.nach_preis";
/// Most stages of `modellwahl.stufen` (15.22).
pub const STUFEN_MAX: usize = 16;
/// Most pairs of one stage of `modellwahl.stufen` (15.22).
pub const STUFENEINTRAEGE_MAX: usize = 16;
/// The key of the release of models per provider and model (15.25, A196 a).
pub const MODELLFREIGABE: &str = "modellfreigabe";
/// Most entries of `modellfreigabe` on one level (15.25): a list of the model choice holds at most 200 models, so five full
/// lists with the entries of their providers fit (5 x 201 = 1005), and an entry stays when its model is gone (A196).
pub const MODELLFREIGABE_MAX: usize = 1024;
/// The values of `neue_modelle` of an entry of a provider in `modellfreigabe` (15.25): a new model is released at once, or only
/// by an entry of its own. Without an entry `nach_freigabe` holds.
pub const NEUE_MODELLE: [&str; 2] = ["sofort", "nach_freigabe"];
/// The key of the switch of the cost evaluation (15.18, A86).
pub const KOSTEN_AUSWERTUNG: &str = "kosten.auswertung";
/// The key of the budgets per project or customer (15.18, A86).
pub const KOSTEN_BUDGETS: &str = "kosten.budgets";
/// The key of the customer of each project (15.18, A86).
pub const KOSTEN_KUNDEN: &str = "kosten.kunden";
/// Most entries of `kosten.budgets` (15.18).
pub const BUDGETS_MAX: usize = 256;
/// Most entries of `kosten.kunden` (15.18).
pub const KUNDEN_MAX: usize = 256;
/// Largest limit of a budget, 10^15 in units of 10^-einheit of `kosten.preise` (15.18).
pub const GRENZE_MAX: i64 = 1_000_000_000_000_000;
/// The option "KI-Kennzeichnung prüfen" per customer (15.19, A77).
pub const KI_KENNZEICHNUNG: &str = "optionen.ki_kennzeichnung";
/// The option "Entwurfsmarkierung" (15.19, A78).
pub const ENTWURFSMARKIERUNG: &str = "optionen.entwurfsmarkierung";
/// The option "Inventar" (15.19, A94); default on.
pub const INVENTAR: &str = "optionen.inventar";
/// The maintained fields of the inventory (15.19, A94).
pub const INVENTAR_PFLEGE: &str = "inventar.pflege";
/// The lock of the export gate for a draft that no person has accepted (15.19, A78; decision of the orchestrator on the export gate);
/// default on, the safe default. Only the company switches it off.
pub const ENTWURF_SPERRT: &str = "export_tor.entwurf_sperrt";
/// The retention of the audit chain in days (15.1.3, A103): `0` keeps everything; only the company sets it.
pub const PROTOKOLL_AUFBEWAHRUNG: &str = "protokoll.aufbewahrung_tage";
/// Largest retention in days (15.1.3, as `protokoll.aufbewahrung_tage` of version 1, section 3.1).
pub const AUFBEWAHRUNG_MAX: i64 = 36_500;
/// The default retention in days (15.1.3, A103; version 1, section 3.1).
pub const AUFBEWAHRUNG_VORGABE: i64 = 365;
/// Who may see the audit chain (15.1.4, A102, A103; contract 6 version 2, section 4.6): `niemand`, `rolle` or `rolle-vier-augen`.
pub const EINSICHT_REGEL: &str = "einsicht.regel";
/// The values of [`EINSICHT_REGEL`], the strictest first (15.1.4): moving to a later one loosens.
pub const EINSICHT_REGELN: [&str; 3] = ["niemand", "rolle-vier-augen", "rolle"];
/// The default of [`EINSICHT_REGEL`] (contract 6 version 2, section 2, finding B6).
pub const EINSICHT_REGEL_VORGABE: &str = "rolle-vier-augen";
/// The allowed purposes of a look into the chain (15.1.4): keys, never free text (A104).
pub const EINSICHT_ZWECKE: &str = "einsicht.zwecke";
/// The default of [`EINSICHT_ZWECKE`] (contract 6 version 2, section 2).
pub const EINSICHT_ZWECKE_VORGABE: [&str; 3] = ["pruefung", "vorfall", "auskunft"];
/// Most purposes in [`EINSICHT_ZWECKE`] (contract 6 version 2, section 2).
pub const EINSICHT_ZWECKE_MAX: usize = 32;
/// The deadline of a request and of the pick-up of a look in milliseconds (15.1.4; contract 6 version 2, `antrag_frist_ms`).
pub const EINSICHT_ANTRAG_FRIST: &str = "einsicht.antrag_frist_ms";
/// The default of [`EINSICHT_ANTRAG_FRIST`] (contract 6 version 2, section 2).
pub const EINSICHT_ANTRAG_FRIST_VORGABE: i64 = 600_000;
/// Most customers in [`KI_KENNZEICHNUNG`] (15.19).
pub const KENNZEICHNUNG_KUNDEN_MAX: usize = 256;
/// Most bytes of a mandatory text of [`KI_KENNZEICHNUNG`] (15.19).
pub const PFLICHTTEXT_MAX: usize = 512;
/// The closed list of places of [`KI_KENNZEICHNUNG`] (15.19).
pub const ORTE: [&str; 2] = ["doku", "quelltext"];
/// Most entries of [`INVENTAR_PFLEGE`] (15.19).
pub const PFLEGE_MAX: usize = 512;
/// Most bytes of `zweck` of an entry of [`INVENTAR_PFLEGE`] (15.19).
pub const ZWECK_MAX: usize = 256;
/// The kinds of entries of the inventory, in the order of its output (15.19).
pub const INVENTAR_ARTEN: [&str; 4] = ["route", "modell", "harness", "mcp"];
/// The values of `status` of an entry of [`INVENTAR_PFLEGE`] (15.19); information only, it locks nothing.
pub const INVENTAR_STATUS: [&str; 3] = ["aktiv", "in_pruefung", "ausser_betrieb"];
/// The four maintained fields of an entry of the inventory (15.19).
pub const PFLEGEFELDER: [&str; 4] = ["zweck", "verantwortlich", "status", "pruefdatum"];

const ALLE: &[Platz] = &[Platz::Firma, Platz::Gruppe, Platz::Nutzer];
const NUR_FIRMA: &[Platz] = &[Platz::Firma];

const fn e(
    schluessel: &'static str,
    bereich: Bereich,
    ebenen: &'static [Platz],
    typ: Typ,
    vorgabe: Vorgabe,
    richtung: Richtung,
) -> Eintrag {
    Eintrag {
        schluessel,
        bereich,
        ebenen,
        typ,
        vorgabe,
        richtung,
    }
}

/// The catalogue of the pilot, in the order of the table of 15.1.
pub const KATALOG: [Eintrag; 39] = [
    e(
        "aussehen.thema",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["system", "hell", "dunkel"]),
        Vorgabe::Text("system"),
        Richtung::Frei,
    ),
    e(
        "aussehen.farbsatz",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["grau", "blauschwarz"]),
        Vorgabe::Text("grau"),
        Richtung::Frei,
    ),
    e(
        "aussehen.terminal",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&["dunkel", "hell", "thema"]),
        Vorgabe::Text("dunkel"),
        Richtung::Frei,
    ),
    e(
        "terminal.schriftgroesse",
        Bereich::Nutzer,
        ALLE,
        Typ::Ganzzahl(9, 32),
        Vorgabe::Zahl(13),
        Richtung::Frei,
    ),
    e(
        "sitzung.harness",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&HARNESSES),
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "sitzung.modell",
        Bereich::Nutzer,
        ALLE,
        Typ::Modell,
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "sitzung.effort",
        Bereich::Nutzer,
        ALLE,
        Typ::Wahl(&ALLE_EFFORTS),
        Vorgabe::Null,
        Richtung::Frei,
    ),
    e(
        "harnesses",
        Bereich::Admin,
        ALLE,
        Typ::Klassenliste(Element::Harness),
        Vorgabe::Objekt,
        Richtung::Schnitt,
    ),
    e(
        "modelle",
        Bereich::Admin,
        ALLE,
        Typ::Klassenliste(Element::Modell),
        Vorgabe::Objekt,
        Richtung::Schnitt,
    ),
    e(
        "effort.grenzen",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Grenzen,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
    e(
        "optionen.copilot_ohne_rueckfrage",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.herabstufen",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.lokale_ca",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        "optionen.copilot_telemetrie",
        Bereich::Admin,
        ALLE,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::AusStrenger,
    ),
    e(
        "optionen.copilot_eingeschraenktes_token",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        "optionen.herstellerzugang",
        Bereich::Admin,
        &[],
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::Fest,
    ),
    e(
        "leseklassen",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Leseklassen,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ), // the deadlines of a release that the point reads from contract 2, block `mcp` (15.1.2)
    e(
        "aufsicht.freigabefrist_ms",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(1, FRIST_MAX),
        Vorgabe::Zahl(60_000),
        Richtung::NurFirma,
    ),
    e(
        "aufsicht.einloesefrist_ms",
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(1, FRIST_MAX),
        Vorgabe::Zahl(300_000),
        Richtung::NurFirma,
    ), // the rule file of the gate (15.15): the union over every level, the servers only from the company
    e(
        GATE_SPERRLISTE,
        Bereich::Admin,
        ALLE,
        Typ::Sperrliste,
        Vorgabe::Liste,
        Richtung::Vereinigung,
    ),
    e(
        GATE_MCP,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Serverliste,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ), // the price per route and model (15.16, A85): only the company, read by the start of a run
    e(
        KOSTEN_PREISE,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Preise,
        Vorgabe::Objekt,
        Richtung::NurFirma,
    ),
    e(
        KOSTEN_MITSCHREIBEN,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::An,
        Richtung::NurFirma,
    ), // the data classes per provider and model (15.20, A194): the company loosens, a group and a person only narrow
    e(
        MODELLKLASSEN,
        Bereich::Admin,
        ALLE,
        Typ::Modellklassen,
        Vorgabe::Liste,
        Richtung::Schnitt,
    ), // the release of models per provider and model (15.25, A196 a): the company releases, a group and a person only withdraw
    e(
        MODELLFREIGABE,
        Bereich::Admin,
        ALLE,
        Typ::Modellfreigabe,
        Vorgabe::Liste,
        Richtung::Schnitt,
    ), // the cost evaluation and the budgets (15.18, A86): only the company, read by the evaluation command
    e(
        KOSTEN_AUSWERTUNG,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        KOSTEN_BUDGETS,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Budgets,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
    e(
        KOSTEN_KUNDEN,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Kundenzuordnung,
        Vorgabe::Objekt,
        Richtung::NurFirma,
    ), // the duties of the operator (15.19): all five only from the company
    e(
        KI_KENNZEICHNUNG,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Kennzeichnung,
        Vorgabe::Objekt,
        Richtung::NurFirma,
    ),
    e(
        ENTWURFSMARKIERUNG,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    e(
        INVENTAR,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::An,
        Richtung::NurFirma,
    ),
    e(
        INVENTAR_PFLEGE,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Pflege,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
    e(
        ENTWURF_SPERRT,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::An,
        Richtung::NurFirma,
    ), // the model stages and the choice by price (15.22, A29, A87): only the company
    e(
        MODELLWAHL_STUFEN,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Stufen,
        Vorgabe::Liste,
        Richtung::NurFirma,
    ),
    e(
        MODELLWAHL_NACH_PREIS,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Schalter,
        Vorgabe::Aus,
        Richtung::NurFirma,
    ),
    // the retention of the audit chain (15.1.3, A103): only the company; every change counts as a loosening (15.12.7)
    e(
        PROTOKOLL_AUFBEWAHRUNG,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(0, AUFBEWAHRUNG_MAX),
        Vorgabe::Zahl(AUFBEWAHRUNG_VORGABE),
        Richtung::NurFirma,
    ),
    // the rule, the purposes and the deadline of a look into the chain (15.1.4, A102, A103): only the company
    e(
        EINSICHT_REGEL,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Wahl(&EINSICHT_REGELN),
        Vorgabe::Text(EINSICHT_REGEL_VORGABE),
        Richtung::NurFirma,
    ),
    e(
        EINSICHT_ZWECKE,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Zwecke,
        Vorgabe::Texte(&EINSICHT_ZWECKE_VORGABE),
        Richtung::NurFirma,
    ),
    e(
        EINSICHT_ANTRAG_FRIST,
        Bereich::Admin,
        NUR_FIRMA,
        Typ::Ganzzahl(1, 86_400_000),
        Vorgabe::Zahl(EINSICHT_ANTRAG_FRIST_VORGABE),
        Richtung::NurFirma,
    ),
];

/// Name of the key `leseklassen`.
pub const LESEKLASSEN: &str = "leseklassen";

/// The line of the catalogue for `schluessel`, `None` for a key that is not in it.
#[must_use]
pub fn eintrag(schluessel: &str) -> Option<&'static Eintrag> {
    KATALOG.iter().find(|e| e.schluessel == schluessel)
}

/// `true` for a model name: 1 to 128 characters from `A-Z a-z 0-9 . _ : / @ + -`.
#[must_use]
pub fn ist_modell(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/@+-".contains(&b))
}

/// `true` for a key in identifier form: `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn ist_kennung(s: &str) -> bool {
    let mut b = s.bytes();
    let Some(erstes) = b.next() else {
        return false;
    };
    s.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && b.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || b"._-".contains(&x))
}

/// `true` for a pseudonym: `ps_` and 32 hex digits in lower case (`^ps_[0-9a-f]{32}$`).
#[must_use]
pub fn ist_pseudonym(s: &str) -> bool {
    s.strip_prefix("ps_").is_some_and(|rest| {
        rest.len() == 32
            && rest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// `true` for an entry of the block list of the gate (gate 5.4): 1 to 256 bytes of ASCII without a control character except tab
/// (`\n`, `\r` and DEL are control characters), with at least one word, that is one byte that is neither space nor tab.
#[must_use]
pub fn ist_sperreintrag(s: &str) -> bool {
    s.len() <= SPERREINTRAG_MAX
        && s.bytes().all(|b| b == b'\t' || (b' '..=b'~').contains(&b))
        && s.bytes().any(|b| b != b' ' && b != b'\t')
}

/// `true` if `wert` is a list of at most `max` texts, each once and each satisfying `gut`.
fn liste_gut(wert: &Value, max: usize, gut: impl Fn(&str) -> bool) -> bool {
    wert.as_array()
        .is_some_and(|l| l.len() <= max && texte_ohne_doppel(l, gut))
}

fn ist_ganzzahl_in(w: &Value, von: i64, bis: i64) -> bool {
    w.as_i64().is_some_and(|z| (von..=bis).contains(&z))
}

/// `true` for a currency: three capital letters (`^[A-Z]{3}$`, ISO 4217, as the registry of the gateway).
#[must_use]
pub fn ist_waehrung(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
}

/// The models of one route of `kosten.preise`: 1 to 16 objects with exactly `modell` (after [`ist_modell`]), `preis_ein` and
/// `preis_aus` (whole numbers 0 to 1 000 000), no model twice.
fn preismodelle_gut(wert: &Value) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if !(1..=PREISMODELLE_MAX).contains(&liste.len()) {
        return false;
    }
    let mut gesehen: Vec<&str> = Vec::with_capacity(liste.len());
    for m in liste {
        let Some(m) = m.as_object() else {
            return false;
        };
        let Some(modell) = m.get("modell").and_then(Value::as_str) else {
            return false;
        };
        let preise_gut = ["preis_ein", "preis_aus"]
            .iter()
            .all(|p| m.get(*p).is_some_and(|w| ist_ganzzahl_in(w, 0, PREIS_MAX)));
        // the three keys are present, so three keys in all means no further key
        if m.len() != 3 || !ist_modell(modell) || !preise_gut || gesehen.contains(&modell) {
            return false;
        }
        gesehen.push(modell);
    }
    true
}

/// The form of `kosten.preise` (15.16): `{}` (no price), or exactly `waehrung` (after [`ist_waehrung`]), `einheit` (a whole number 0
/// to 9) and `routen`, an object of at most 64 routes; each route key after [`ist_kennung`] with 1 to 16 models after
/// [`preismodelle_gut`]. The limits and names are those of the registry of the gateway (contract 7, section 3).
#[must_use]
pub fn preise_gut(wert: &Value) -> bool {
    let Some(o) = wert.as_object() else {
        return false;
    };
    if o.is_empty() {
        return true;
    }
    let (Some(waehrung), Some(einheit), Some(routen)) = (
        o.get("waehrung").and_then(Value::as_str),
        o.get("einheit"),
        o.get("routen").and_then(Value::as_object),
    ) else {
        return false;
    };
    // the three keys are present, so three keys in all means no further key
    o.len() == 3
        && ist_waehrung(waehrung)
        && ist_ganzzahl_in(einheit, 0, EINHEIT_MAX)
        && routen.len() <= PREISROUTEN_MAX
        && routen
            .iter()
            .all(|(r, m)| ist_kennung(r) && preismodelle_gut(m))
}

/// `true` if every element of `liste` is a text, every text occurs once, and every text satisfies `gut`.
fn texte_ohne_doppel(liste: &[Value], gut: impl Fn(&str) -> bool) -> bool {
    let mut gesehen: Vec<&str> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some(t) = x.as_str() else {
            return false;
        };
        if !gut(t) || gesehen.contains(&t) {
            return false;
        }
        gesehen.push(t);
    }
    true
}

fn klassenliste_gut(wert: &Value, element: Element, klassen: &[String]) -> bool {
    let Some(o) = wert.as_object() else {
        return false;
    };
    o.iter().all(|(k, liste)| {
        klassen.contains(k)
            && liste.as_array().is_some_and(|l| {
                l.len() <= KLASSENLISTE_MAX
                    && texte_ohne_doppel(l, |t| match element {
                        Element::Harness => HARNESSES.contains(&t),
                        Element::Modell => ist_modell(t),
                    })
            })
    })
}

/// One entry of `modellklassen` (15.20): the provider, the model (`None` for the entry of the provider) and the positions of its
/// classes in `klassen`, ascending. `None` unless the entry has exactly `anbieter` after [`ist_kennung`], `klassen` and, if
/// present, `modell` after [`ist_modell`] (`null` is no model), and `klassen` is a list of distinct classes of `klassen`, also
/// empty.
#[must_use]
pub fn modellklasse<'a>(
    x: &'a Value,
    klassen: &[String],
) -> Option<(&'a str, Option<&'a str>, Vec<usize>)> {
    let o = x.as_object()?;
    let anbieter = o.get("anbieter")?.as_str().filter(|a| ist_kennung(a))?;
    let modell = match o.get("modell") {
        None => None,
        Some(m) => Some(m.as_str().filter(|m| ist_modell(m))?),
    };
    let liste = o.get("klassen")?.as_array()?;
    // `anbieter` and `klassen` are present, so one more key is only `modell`
    if o.len() != 2 + usize::from(modell.is_some()) {
        return None;
    }
    let mut lagen = Vec::with_capacity(liste.len());
    for k in liste {
        let lage = klassen
            .iter()
            .position(|c| Some(c.as_str()) == k.as_str())?;
        if lagen.contains(&lage) {
            return None;
        }
        lagen.push(lage);
    }
    lagen.sort_unstable();
    Some((anbieter, modell, lagen))
}

/// The form of `modellklassen` (15.20): a list of at most 256 entries after [`modellklasse`], no pair of provider and model twice
/// (a missing model is a value of its own).
fn modellklassen_gut(wert: &Value, klassen: &[String]) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > MODELLKLASSEN_MAX {
        return false;
    }
    let mut paare: Vec<(&str, Option<&str>)> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some((anbieter, modell, _)) = modellklasse(x, klassen) else {
            return false;
        };
        if paare.contains(&(anbieter, modell)) {
            return false;
        }
        paare.push((anbieter, modell));
    }
    true
}

/// One entry of `modellfreigabe` as [`freigabeeintrag`] reads it: provider, model (`None` for the entry of the provider) and its
/// statement (`true` for `sofort` or `freigegeben: true`).
pub type Freigabeteil<'a> = (&'a str, Option<&'a str>, bool);

/// One entry of `modellfreigabe` (15.25). `None` unless the entry has exactly `anbieter` after [`ist_kennung`] and either
/// `neue_modelle` with a value of [`NEUE_MODELLE`] (the entry of the provider) or `modell` after [`ist_modell`] (`null` is no
/// model) and `freigegeben`, a truth value (the entry of a pair).
#[must_use]
pub fn freigabeeintrag(x: &Value) -> Option<Freigabeteil<'_>> {
    let o = x.as_object()?;
    let anbieter = o.get("anbieter")?.as_str().filter(|a| ist_kennung(a))?;
    if o.len() == 2
        && let Some(n) = o.get("neue_modelle")
    {
        let n = n.as_str().filter(|n| NEUE_MODELLE.contains(n))?;
        return Some((anbieter, None, n == "sofort"));
    }
    if o.len() != 3 {
        return None;
    }
    let modell = o.get("modell")?.as_str().filter(|m| ist_modell(m))?;
    let frei = o.get("freigegeben")?.as_bool()?;
    Some((anbieter, Some(modell), frei))
}

/// Every entry of a value of `modellfreigabe` after [`freigabeeintrag`]; `None` if one has not that form or the value is no list.
#[must_use]
pub fn freigabeliste(wert: &Value) -> Option<Vec<Freigabeteil<'_>>> {
    wert.as_array()?.iter().map(freigabeeintrag).collect()
}

/// The release that the entries of one value give the pair of `anbieter` and `modell` (15.25): the entry of the pair, else for a
/// model the entry of its provider (`sofort`), else `false` (`nach_freigabe`, the default). With `modell` `None` the entry of the
/// provider alone: the release of a model that has no entry of its own.
#[must_use]
pub fn freigegeben_in(
    eintraege: &[Freigabeteil<'_>],
    anbieter: &str,
    modell: Option<&str>,
) -> bool {
    let finde = |m: Option<&str>| {
        eintraege
            .iter()
            .find(|(a, x, _)| *a == anbieter && *x == m)
            .map(|(_, _, f)| *f)
    };
    finde(modell)
        .or_else(|| modell.and_then(|_| finde(None)))
        .unwrap_or(false)
}

/// The form of `modellfreigabe` (15.25): a list of at most [`MODELLFREIGABE_MAX`] entries after [`freigabeeintrag`], no pair of
/// provider and model twice (a missing model is a value of its own).
fn modellfreigabe_gut(wert: &Value) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > MODELLFREIGABE_MAX {
        return false;
    }
    let mut paare = std::collections::BTreeSet::new();
    liste.iter().all(|x| {
        freigabeeintrag(x).is_some_and(|(anbieter, modell, _)| paare.insert((anbieter, modell)))
    })
}

fn efforts_von(harness: &str) -> &'static [&'static str] {
    EFFORTS
        .iter()
        .find(|(h, _)| *h == harness)
        .map_or(&[], |(_, w)| w)
}

fn grenzen_gut(wert: &Value, klassen: &[String]) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > GRENZEN_MAX {
        return false;
    }
    let mut gesehen: Vec<(&str, Option<&str>, Option<&str>)> = Vec::with_capacity(liste.len());
    for g in liste {
        let Some(g) = g.as_object() else {
            return false;
        };
        // `vorgabe` as in contract 2 (entry `vorgabe`, stage 36); alt: only `harness`, `klasse`, `modell` and `erlaubt`
        if g.keys().any(|k| {
            !matches!(
                k.as_str(),
                "harness" | "klasse" | "modell" | "erlaubt" | "vorgabe"
            )
        }) {
            return false;
        }
        let Some(h) = g.get("harness").and_then(Value::as_str) else {
            return false;
        };
        if !HARNESSES.contains(&h) {
            return false;
        }
        let klasse = match g.get("klasse") {
            None => None,
            Some(k) => match k.as_str() {
                Some(k) if klassen.iter().any(|x| x == k) => Some(k),
                _ => return false,
            },
        };
        let modell = match g.get("modell") {
            None => None,
            Some(m) => match m.as_str() {
                Some(m) if ist_modell(m) => Some(m),
                _ => return false,
            },
        };
        let Some(erlaubt) = g.get("erlaubt").and_then(Value::as_array) else {
            return false;
        };
        let werte = efforts_von(h);
        if !(1..=werte.len()).contains(&erlaubt.len())
            || !texte_ohne_doppel(erlaubt, |t| werte.contains(&t))
        {
            return false;
        }
        // contract 2, "Vorgabe eines Starts": a value of the harness, need not stand in `erlaubt` (stage 18 of contract 1 checks it)
        if let Some(v) = g.get("vorgabe")
            && !v.as_str().is_some_and(|v| werte.contains(&v))
        {
            return false;
        }
        let schluessel = (h, klasse, modell);
        if gesehen.contains(&schluessel) {
            return false;
        }
        gesehen.push(schluessel);
    }
    true
}

/// The kind of a budget (15.18): the key that names what the budget is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Budgetart {
    /// A budget for a customer (`kunde`). Before `Projekt`, as the texts in byte order.
    Kunde,
    /// A budget for a project (`projekt`).
    Projekt,
}

impl Budgetart {
    /// The key of the entry, `kunde` or `projekt`.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Budgetart::Kunde => "kunde",
            Budgetart::Projekt => "projekt",
        }
    }
}

/// One entry of `kosten.budgets` read after its form (15.18): kind, identifier and limit; `None` for any other form. The entry has
/// exactly two keys: one of `projekt` or `kunde` with an identifier after [`ist_kennung`], and `grenze`, an integer from 1 to
/// [`GRENZE_MAX`] (a number with a fraction, `1.0` too, is no integer).
#[must_use]
pub fn budget(x: &Value) -> Option<(Budgetart, &str, i64)> {
    let o = x.as_object()?;
    if o.len() != 2 {
        return None;
    }
    let grenze = o
        .get("grenze")?
        .as_i64()
        .filter(|g| (1..=GRENZE_MAX).contains(g))?;
    let (art, kennung) = match (o.get("projekt"), o.get("kunde")) {
        (Some(k), None) => (Budgetart::Projekt, k),
        (None, Some(k)) => (Budgetart::Kunde, k),
        _ => return None,
    };
    let kennung = kennung.as_str().filter(|k| ist_kennung(k))?;
    Some((art, kennung, grenze))
}

/// `true` for a value of `kosten.budgets` (15.18): a list of at most 256 entries of the form of [`budget`], no kind and identifier
/// twice. A project and a customer may have the same identifier, as routes and customers in contract 2.
#[must_use]
pub fn budgets_gut(wert: &Value) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > BUDGETS_MAX {
        return false;
    }
    let mut gesehen: Vec<(Budgetart, &str)> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some((art, kennung, _)) = budget(x) else {
            return false;
        };
        if gesehen.contains(&(art, kennung)) {
            return false;
        }
        gesehen.push((art, kennung));
    }
    true
}

/// `true` for a value of `kosten.kunden` (15.18): an object of at most 256 entries, each project and each customer after
/// [`ist_kennung`]. A key twice is already an error of the strict reader.
#[must_use]
pub fn kunden_gut(wert: &Value) -> bool {
    wert.as_object().is_some_and(|o| {
        o.len() <= KUNDEN_MAX
            && o.iter()
                .all(|(p, k)| ist_kennung(p) && k.as_str().is_some_and(ist_kennung))
    })
}

/// The display names of the groups after 3.1 (stages 8, 9, 11, 14a and 14b): at most 256 entries, each key in identifier
/// form and a key of `gruppen`, each name 1 to 64 characters without a control character (U+0000 to U+001F, U+007F), no name twice
/// (the same characters, case counts).
#[must_use]
pub fn gruppennamen_gut(namen: &[(String, String)], gruppen: &[(String, Vec<String>)]) -> bool {
    if namen.len() > GRUPPENNAMEN_MAX {
        return false;
    }
    for (i, (schluessel, name)) in namen.iter().enumerate() {
        let laenge = name.chars().count();
        if !ist_kennung(schluessel)
            || !gruppen.iter().any(|(g, _)| g == schluessel)
            || !(1..=GRUPPENNAME_MAX).contains(&laenge)
            || name.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}')
            || namen[..i].iter().any(|(_, n)| n == name)
        {
            return false;
        }
    }
    true
}

/// The form of `leseklassen` with pseudonyms (15.11): at most 4096 objects with exactly `ebene`, `wer` and `klasse`
/// as texts; `ebene` `gruppe` with a key of `gruppen`, `ebene` `nutzer` with a pseudonym; `klasse` byte for byte in
/// `klassen`; each pair of `ebene` and `wer` once.
#[must_use]
pub fn leseklassen_gut(
    wert: &Value,
    klassen: &[String],
    gruppen: &[(String, Vec<String>)],
) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > LESEKLASSEN_MAX {
        return false;
    }
    let mut paare: Vec<(&str, &str)> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some(x) = x.as_object() else {
            return false;
        };
        if x.len() != 3 {
            return false;
        }
        let (Some(ebene), Some(wer), Some(klasse)) = (
            x.get("ebene").and_then(Value::as_str),
            x.get("wer").and_then(Value::as_str),
            x.get("klasse").and_then(Value::as_str),
        ) else {
            return false;
        };
        let wer_gut = match ebene {
            "gruppe" => ist_kennung(wer) && gruppen.iter().any(|(g, _)| g == wer),
            "nutzer" => ist_pseudonym(wer),
            _ => false,
        };
        if !wer_gut || !klassen.iter().any(|k| k == klasse) || paare.contains(&(ebene, wer)) {
            return false;
        }
        paare.push((ebene, wer));
    }
    true
}

/// `true` for a free text of the duties (15.19): 1 to `max` bytes of UTF-8, no control character (U+0000 to U+001F, U+007F), and
/// at least one character other than a space.
#[must_use]
pub fn ist_freitext(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && !s.chars().any(|c| c < ' ' || c == '\u{7f}')
        && s.chars().any(|c| c != ' ')
}

/// `true` for a date `JJJJ-MM-TT` that is a day of the Gregorian calendar from the year 1 on (15.19, `pruefdatum`); no clock is read.
#[must_use]
pub fn ist_datum(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, x)| i == 4 || i == 7 || x.is_ascii_digit())
    {
        return false;
    }
    let zahl = |r: std::ops::Range<usize>| -> u32 {
        b[r].iter().fold(0, |a, x| a * 10 + u32::from(x - b'0'))
    };
    let (jahr, monat, tag) = (zahl(0..4), zahl(5..7), zahl(8..10));
    let schalt = (jahr % 4 == 0 && jahr % 100 != 0) || jahr % 400 == 0;
    let tage = match monat {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if schalt => 29,
        2 => 28,
        _ => return false,
    };
    jahr >= 1 && (1..=tage).contains(&tag)
}

/// `true` if `name` is a name of the kind `art` of the inventory (15.19): a key for `route` and `mcp`, a model name for `modell`,
/// a harness of the table of contract 1 for `harness`.
#[must_use]
pub fn name_gut(art: &str, name: &str) -> bool {
    match art {
        "route" | "mcp" => ist_kennung(name),
        "modell" => ist_modell(name),
        "harness" => HARNESSES.contains(&name),
        _ => false,
    }
}

/// `true` for a value of [`KI_KENNZEICHNUNG`] (15.19, A77): an object of at most 256 customers in identifier form, each with exactly
/// `an` (truth value), `text` (free text of 1 to 512 bytes) and `orte` (distinct values of [`ORTE`], not empty when `an` is true).
#[must_use]
pub fn kennzeichnung_gut(wert: &Value) -> bool {
    let Some(kunden) = wert.as_object() else {
        return false;
    };
    kunden.len() <= KENNZEICHNUNG_KUNDEN_MAX
        && kunden.iter().all(|(kunde, x)| {
            let Some(x) = x.as_object() else {
                return false;
            };
            let an = x.get("an").and_then(Value::as_bool);
            let text_gut = x
                .get("text")
                .and_then(Value::as_str)
                .is_some_and(|t| ist_freitext(t, PFLICHTTEXT_MAX));
            let orte = x.get("orte").and_then(Value::as_array);
            ist_kennung(kunde)
                && x.len() == 3
                && text_gut
                && an.is_some_and(|an| {
                    orte.is_some_and(|o| {
                        texte_ohne_doppel(o, |t| ORTE.contains(&t)) && (!an || !o.is_empty())
                    })
                })
        })
}

/// `true` for one entry of [`INVENTAR_PFLEGE`]: `art` and `name` and at most the four fields of [`PFLEGEFELDER`], no other key, no
/// `null`.
fn pflegeeintrag_gut(x: &Map<String, Value>) -> bool {
    let art = x.get("art").and_then(Value::as_str);
    let name = x.get("name").and_then(Value::as_str);
    let felder_gut = x.iter().all(|(k, v)| match k.as_str() {
        "art" | "name" => true,
        "zweck" => v.as_str().is_some_and(|t| ist_freitext(t, ZWECK_MAX)),
        "verantwortlich" => v.as_str().is_some_and(ist_kennung),
        "status" => v.as_str().is_some_and(|t| INVENTAR_STATUS.contains(&t)),
        "pruefdatum" => v.as_str().is_some_and(ist_datum),
        _ => false,
    });
    felder_gut && art.zip(name).is_some_and(|(a, n)| name_gut(a, n))
}

/// `true` for a value of [`INVENTAR_PFLEGE`] (15.19, A94): a list of at most 512 entries, each pair of `art` and `name` once.
#[must_use]
pub fn pflege_gut(wert: &Value) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    let mut paare: Vec<(&str, &str)> = Vec::with_capacity(liste.len());
    for x in liste {
        let Some(x) = x.as_object() else {
            return false;
        };
        if !pflegeeintrag_gut(x) {
            return false;
        }
        let paar = (
            x["art"].as_str().unwrap_or_default(),
            x["name"].as_str().unwrap_or_default(),
        );
        if paare.contains(&paar) {
            return false;
        }
        paare.push(paar);
    }
    liste.len() <= PFLEGE_MAX
}

/// The form of `modellwahl.stufen` (15.22): a list of at most 16 stages in order of rank (the first is the highest), each exactly
/// `name` (after [`ist_kennung`]) and `eintraege`, 1 to 16 objects exactly `route` (after [`ist_kennung`]) and `modell` (after
/// [`ist_modell`]). No name twice, and no pair of route and model twice, neither in one stage nor in two.
#[must_use]
pub fn stufen_gut(wert: &Value) -> bool {
    let Some(liste) = wert.as_array() else {
        return false;
    };
    if liste.len() > STUFEN_MAX {
        return false;
    }
    let mut namen: Vec<&str> = Vec::with_capacity(liste.len());
    let mut paare: Vec<(&str, &str)> = Vec::new();
    for stufe in liste {
        let Some(o) = stufe.as_object() else {
            return false;
        };
        let (Some(name), Some(eintraege)) = (
            o.get("name").and_then(Value::as_str),
            o.get("eintraege").and_then(Value::as_array),
        ) else {
            return false;
        };
        // both keys are present, so two keys in all means no further key
        if o.len() != 2
            || !ist_kennung(name)
            || namen.contains(&name)
            || !(1..=STUFENEINTRAEGE_MAX).contains(&eintraege.len())
        {
            return false;
        }
        namen.push(name);
        for x in eintraege {
            let Some(x) = x.as_object() else {
                return false;
            };
            let (Some(route), Some(modell)) = (
                x.get("route").and_then(Value::as_str),
                x.get("modell").and_then(Value::as_str),
            ) else {
                return false;
            };
            if x.len() != 2
                || !ist_kennung(route)
                || !ist_modell(modell)
                || paare.contains(&(route, modell))
            {
                return false;
            }
            paare.push((route, modell));
        }
    }
    true
}

/// `true` if `wert` (not `null`) has type, values and limits of the line `e` (stage 7 of 15.4).
#[must_use]
pub fn wert_gueltig(
    e: &Eintrag,
    wert: &Value,
    klassen: &[String],
    gruppen: &[(String, Vec<String>)],
) -> bool {
    match e.typ {
        Typ::Wahl(werte) => wert.as_str().is_some_and(|t| werte.contains(&t)),
        Typ::Ganzzahl(von, bis) => ist_ganzzahl_in(wert, von, bis),
        Typ::Modell => wert.as_str().is_some_and(ist_modell),
        Typ::Schalter => wert.is_boolean(),
        Typ::Klassenliste(element) => klassenliste_gut(wert, element, klassen),
        Typ::Grenzen => grenzen_gut(wert, klassen),
        Typ::Leseklassen => leseklassen_gut(wert, klassen, gruppen),
        Typ::Sperrliste => liste_gut(wert, SPERRLISTE_MAX, ist_sperreintrag),
        Typ::Serverliste => liste_gut(wert, SERVER_MAX, ist_kennung),
        Typ::Preise => preise_gut(wert),
        Typ::Modellklassen => modellklassen_gut(wert, klassen),
        Typ::Modellfreigabe => modellfreigabe_gut(wert),
        Typ::Budgets => budgets_gut(wert),
        Typ::Kundenzuordnung => kunden_gut(wert),
        Typ::Kennzeichnung => kennzeichnung_gut(wert),
        Typ::Pflege => pflege_gut(wert),
        Typ::Zwecke => {
            liste_gut(wert, EINSICHT_ZWECKE_MAX, ist_kennung)
                && wert.as_array().is_some_and(|l| !l.is_empty())
        }
        Typ::Stufen => stufen_gut(wert),
    }
}

/// The class names that `wert` of the line `e` names, once each, in the order they first occur: the keys of a list per class, the
/// `klasse` of the limits of the effort and the classes of the entries of `modellklassen`. Empty for every other type and for a
/// value without that form. The write helper knows no settings file (15.12.3, stage H10); it checks a value against exactly these
/// classes.
#[must_use]
pub fn klassen_im_wert(e: &Eintrag, wert: &Value) -> Vec<String> {
    let mut aus: Vec<String> = Vec::new();
    let mut dazu = |k: &str| {
        if !aus.iter().any(|x| x == k) {
            aus.push(k.to_owned());
        }
    };
    match e.typ {
        Typ::Klassenliste(_) => {
            for k in wert.as_object().into_iter().flat_map(Map::keys) {
                dazu(k.as_str());
            }
        }
        Typ::Grenzen => {
            for g in wert.as_array().into_iter().flatten() {
                if let Some(k) = g.get("klasse").and_then(Value::as_str) {
                    dazu(k);
                }
            }
        }
        Typ::Modellklassen => {
            for x in wert.as_array().into_iter().flatten() {
                let liste = x.get("klassen").and_then(Value::as_array);
                for k in liste.into_iter().flatten().filter_map(Value::as_str) {
                    dazu(k);
                }
            }
        }
        _ => {}
    }
    aus
}

/// Type, values and limits of `wert` after the line `e` without the settings file (15.12.3, stage H10 of the write helper): as
/// [`wert_gueltig`] with the classes that the value names itself ([`klassen_im_wert`]) and no group; `null` is never valid. Whether
/// a class is one of the settings file the helper cannot know. The service checks that before (stage 2), the loader at every load
/// (15.12.6).
#[must_use]
pub fn wert_der_form(e: &Eintrag, wert: &Value) -> bool {
    !wert.is_null() && wert_gueltig(e, wert, &klassen_im_wert(e, wert), &[])
}

/// The switches whose value `true` is the stricter one (15.1): turning one off loosens (15.12.7).
pub const STRENGER_AN: [&str; 4] = [
    KOSTEN_MITSCHREIBEN,
    ENTWURFSMARKIERUNG,
    INVENTAR,
    ENTWURF_SPERRT,
];

/// The switches whose value `true` loosens (15.1, column „an“): turning one on loosens (15.12.7).
pub const LOCKER_AN: [&str; 4] = [
    "optionen.copilot_ohne_rueckfrage",
    "optionen.herabstufen",
    "optionen.lokale_ca",
    "optionen.copilot_telemetrie",
];

/// The integers whose higher value loosens: the deadlines of a release (15.1.2, 15.12.7).
pub const LOCKER_HOEHER: [&str; 3] = [
    "aufsicht.freigabefrist_ms",
    "aufsicht.einloesefrist_ms",
    EINSICHT_ANTRAG_FRIST,
];

/// `true` if a change of the level `firma` from `alt` to `neu` loosens the key of line `e` (G4, contract 15.12.7). `None` and `null`
/// stand for no value at that place; then the default of the catalogue counts. The rule goes by the kind of field. Where it cannot
/// decide, every change counts as a loosening (fail closed). The same value is never a loosening.
///
/// - A switch of [`STRENGER_AN`] loosens when it is no longer `true`, one of [`LOCKER_AN`] when it is no longer `false`; any other
///   switch loosens with every change.
/// - A deadline of [`LOCKER_HOEHER`] loosens when it grows.
/// - A list per class (direction `schnitt`): a class without a list is open, so a class that loses its list or a list that gains an
///   element loosens. A new class with a list narrows.
/// - `gate.sperrliste` loosens when an entry goes, `gate.mcp` when an entry comes.
/// - `modellklassen`: a new pair with a class, a new class of a pair, or a model entry that goes (its model falls back to the entry
///   of its provider) loosens.
/// - `modellfreigabe`: a pair or a provider that `neu` releases and `alt` does not loosens, after [`freigegeben_in`]; so does an
///   entry `freigegeben: false` that goes while its provider has `sofort`.
/// - `kosten.budgets`: a budget that goes or a higher limit loosens.
/// - `leseklassen` (G4 for the classes of reading, Nachtrag 16.12.2026): see [`leseklassen_lockert`].
/// - Every other type (the limits of the effort, prices, customers, labelling, inventory) loosens with every change.
#[must_use]
pub fn lockert_firma(e: &Eintrag, alt: Option<&Value>, neu: Option<&Value>) -> bool {
    let vorgabe = e.vorgabe.wert();
    let alt = alt.filter(|v| !v.is_null()).unwrap_or(&vorgabe);
    let neu = neu.filter(|v| !v.is_null()).unwrap_or(&vorgabe);
    if alt == neu {
        return false;
    }
    match e.typ {
        Typ::Schalter if STRENGER_AN.contains(&e.schluessel) => *neu != Value::Bool(true),
        Typ::Schalter if LOCKER_AN.contains(&e.schluessel) => *neu != Value::Bool(false),
        Typ::Ganzzahl(..) if LOCKER_HOEHER.contains(&e.schluessel) => {
            !matches!((alt.as_i64(), neu.as_i64()), (Some(a), Some(n)) if n <= a)
        }
        Typ::Klassenliste(_) => klassenliste_lockert(alt, neu),
        Typ::Sperrliste => {
            !matches!((alt.as_array(), neu.as_array()), (Some(a), Some(n)) if a.iter().all(|x| n.contains(x)))
        }
        Typ::Serverliste | Typ::Zwecke => {
            !matches!((alt.as_array(), neu.as_array()), (Some(a), Some(n)) if n.iter().all(|x| a.contains(x)))
        }
        // `einsicht.regel` (15.1.4): a later value of [`EINSICHT_REGELN`] loosens, an earlier one narrows
        Typ::Wahl(_) if e.schluessel == EINSICHT_REGEL => {
            let rang = |v: &Value| {
                v.as_str()
                    .and_then(|t| EINSICHT_REGELN.iter().position(|r| *r == t))
            };
            !matches!((rang(alt), rang(neu)), (Some(a), Some(n)) if n <= a)
        }
        Typ::Modellklassen => modellklassen_lockert(alt, neu),
        Typ::Modellfreigabe => modellfreigabe_lockert(alt, neu),
        Typ::Budgets => budgets_lockert(alt, neu),
        Typ::Leseklassen => leseklassen_lockert(alt, neu),
        _ => true,
    }
}

/// `ebene`, `wer` and `klasse` of every entry of a value of `leseklassen`, `None` if one has not that form or the value is no list.
fn leseeintraege(w: &Value) -> Option<Vec<(&str, &str, &str)>> {
    w.as_array()?
        .iter()
        .map(|x| {
            Some((
                x.get("ebene")?.as_str()?,
                x.get("wer")?.as_str()?,
                x.get("klasse")?.as_str()?,
            ))
        })
        .collect()
}

/// `leseklassen` at the level `firma` (15.12.7), from the two lists alone: the order of the classes and the members of a group stand
/// in the company file, which the write helper does not know, so the rule does without them (the rule of a list per class, one
/// element per reader). It loosens when
/// - `neu` holds an entry that `alt` does not hold exactly: a new reader, or a reader with another class (higher or lower cannot be
///   told without the order, so every other class counts as higher);
/// - an entry with `ebene` `nutzer` of `alt` has no entry for the same `wer` in `neu` while `neu` holds an entry of a group: the person
///   then reads after the highest class of their groups, which may be higher than their own (15.11, F2).
///
/// An entry of a group that goes narrows (the highest class of the rest is never higher), as does an entry of a person that goes
/// while no group reads. A value that is no list of entries loosens.
#[must_use]
pub fn leseklassen_lockert(alt: &Value, neu: &Value) -> bool {
    let (Some(alt), Some(neu)) = (leseeintraege(alt), leseeintraege(neu)) else {
        return true;
    };
    let mehr = neu.iter().any(|x| !alt.contains(x));
    let gruppe_liest = neu.iter().any(|(ebene, _, _)| *ebene != "nutzer");
    let nutzer_weg = alt.iter().any(|(ebene, wer, _)| {
        *ebene == "nutzer" && !neu.iter().any(|(e, w, _)| e == ebene && w == wer)
    });
    mehr || (gruppe_liest && nutzer_weg)
}

/// A list per class at the level `firma` (15.12.7): a class of `alt` without a list in `neu`, or an element of `neu` that the list
/// of `alt` for that class does not hold. A value that is no object loosens.
fn klassenliste_lockert(alt: &Value, neu: &Value) -> bool {
    let (Some(a), Some(n)) = (alt.as_object(), neu.as_object()) else {
        return true;
    };
    a.iter().any(|(k, liste_alt)| {
        let oben = liste_alt.as_array().map_or(&[][..], Vec::as_slice);
        n.get(k).is_none_or(|l| {
            l.as_array()
                .is_none_or(|l| l.iter().any(|x| !oben.contains(x)))
        })
    })
}

/// The parts of an entry of `modellklassen`: provider, model (if named) and classes.
type Modellteil<'a> = (&'a str, Option<&'a str>, &'a [Value]);

/// Provider, model and classes of one entry of `modellklassen`, `None` without that form.
fn modellteile(x: &Value) -> Option<Modellteil<'_>> {
    Some((
        x.get("anbieter")?.as_str()?,
        x.get("modell").and_then(Value::as_str),
        x.get("klassen")?.as_array()?.as_slice(),
    ))
}

/// Every entry of a value of `modellklassen` after [`modellteile`], `None` if one has not that form or the value is no list.
fn modellliste(w: &Value) -> Option<Vec<Modellteil<'_>>> {
    w.as_array()?.iter().map(modellteile).collect()
}

/// `modellklassen` at the level `firma` (15.12.7). A value that is no list of entries loosens.
fn modellklassen_lockert(alt: &Value, neu: &Value) -> bool {
    let (Some(alt), Some(neu)) = (modellliste(alt), modellliste(neu)) else {
        return true;
    };
    let mehr = neu.iter().any(|(anbieter, modell, klassen)| {
        match alt.iter().find(|(a, m, _)| a == anbieter && m == modell) {
            None => !klassen.is_empty(),
            Some((_, _, oben)) => klassen.iter().any(|k| !oben.contains(k)),
        }
    });
    let weg = alt.iter().any(|(anbieter, modell, _)| {
        modell.is_some() && !neu.iter().any(|(a, m, _)| a == anbieter && m == modell)
    });
    mehr || weg
}

/// `modellfreigabe` at the level `firma` (15.12.7): a pair or a provider named by either value that `neu` releases and `alt` does
/// not. A value that is no list of entries loosens.
fn modellfreigabe_lockert(alt: &Value, neu: &Value) -> bool {
    let (Some(alt), Some(neu)) = (freigabeliste(alt), freigabeliste(neu)) else {
        return true;
    };
    alt.iter()
        .chain(&neu)
        .any(|(a, m, _)| freigegeben_in(&neu, a, *m) && !freigegeben_in(&alt, a, *m))
}

/// `kosten.budgets` at the level `firma` (15.12.7): a budget of `alt` that `neu` lacks or whose limit grows. A value that is no list
/// of budgets loosens.
fn budgets_lockert(alt: &Value, neu: &Value) -> bool {
    let lesen = |w: &Value| -> Option<Vec<(Budgetart, String, i64)>> {
        w.as_array()?
            .iter()
            .map(|x| budget(x).map(|(art, k, g)| (art, k.to_owned(), g)))
            .collect()
    };
    let (Some(alt), Some(neu)) = (lesen(alt), lesen(neu)) else {
        return true;
    };
    alt.iter().any(|(art, k, g)| {
        neu.iter()
            .find(|(art_n, k_n, _)| art_n == art && k_n == k)
            .is_none_or(|(_, _, g_n)| g_n > g)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn klassen() -> Vec<String> {
        ["oeffentlich", "intern", "kundendaten"]
            .map(String::from)
            .to_vec()
    }

    fn gruppen() -> Vec<(String, Vec<String>)> {
        vec![("g-eins".to_owned(), vec![])]
    }

    fn gueltig(schluessel: &str, w: &Value) -> bool {
        wert_gueltig(eintrag(schluessel).expect("key"), w, &klassen(), &gruppen())
    }

    #[test]
    fn katalog_wie_15_1() {
        let namen: Vec<&str> = KATALOG.iter().map(|e| e.schluessel).collect();
        assert_eq!(namen.len(), 39);
        assert!(eintrag("admins").is_none());
        assert_eq!(Bereich::Nutzer.text(), "nutzer");
        assert_eq!(Bereich::Admin.text(), "admin");
        assert_eq!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer].map(Platz::text),
            ["firma", "gruppe", "nutzer"]
        );
        let mut alle: Vec<&str> = EFFORTS
            .iter()
            .flat_map(|(_, w)| w.iter().copied())
            .collect();
        alle.sort_unstable();
        alle.dedup();
        assert_eq!(alle, ALLE_EFFORTS);
        assert_eq!(HARNESSES, ["claude", "copilot", "pi", "opencode"]);
        assert_eq!(
            efforts_von("opencode"),
            ["none", "minimal", "low", "medium", "high", "xhigh", "max"]
        );
        assert_eq!(Vorgabe::Zahl(13).wert(), json!(13));
        assert_eq!(Vorgabe::Objekt.wert(), json!({}));
    }

    #[test]
    fn formen() {
        for gut in ["a", "A.b_c:d/e@f+g-h0", &"x".repeat(128)] {
            assert!(ist_modell(gut), "{gut}");
        }
        for schlecht in ["", "a b", "ä", &"x".repeat(129), "a\n"] {
            assert!(!ist_modell(schlecht), "{schlecht:?}");
        }
        for gut in ["g", "0", "g-eins.zwei_3", &"g".repeat(64)] {
            assert!(ist_kennung(gut), "{gut}");
        }
        for schlecht in [
            "",
            "-g",
            ".g",
            "_g",
            "G",
            "g eins",
            &"g".repeat(65),
            "g\n",
            "g/x",
        ] {
            assert!(!ist_kennung(schlecht), "{schlecht:?}");
        }
        assert!(ist_pseudonym("ps_0123456789abcdef0123456789abcdef"));
        for schlecht in [
            "ps_0123456789abcdef0123456789abcde",
            "ps_0123456789abcdef0123456789abcdef0",
            "ps_0123456789ABCDEF0123456789abcdef",
            "ps_0123456789abcdef0123456789abcdeg",
            "px_0123456789abcdef0123456789abcdef",
            "konto-beispiel",
        ] {
            assert!(!ist_pseudonym(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn werte() {
        assert!(gueltig("terminal.schriftgroesse", &json!(9)));
        assert!(gueltig("terminal.schriftgroesse", &json!(32)));
        for w in [json!(8), json!(33), json!(13.0), json!("13"), json!(true)] {
            assert!(!gueltig("terminal.schriftgroesse", &w), "{w}");
        }
        assert!(gueltig("sitzung.effort", &json!("none")));
        assert!(!gueltig("sitzung.effort", &json!("ultra")));
        assert!(gueltig("optionen.herabstufen", &json!(false)));
        assert!(!gueltig("optionen.herabstufen", &json!(0)));
        assert!(gueltig("harnesses", &json!({"intern": ["pi", "claude"]})));
        for w in [
            json!({"geheim": ["pi"]}),
            json!({"intern": ["pi", "pi"]}),
            json!({"intern": ["vi"]}),
            json!({"intern": "pi"}),
            json!(["pi"]),
            json!({"intern": [1]}),
        ] {
            assert!(!gueltig("harnesses", &w), "{w}");
        }
        let siebzehn: Vec<String> = (0..17).map(|i| format!("m{i}")).collect();
        assert!(gueltig("modelle", &json!({"intern": siebzehn[..16]})));
        assert!(!gueltig("modelle", &json!({"intern": siebzehn})));
        assert!(!gueltig("modelle", &json!({"intern": ["a b"]})));
    }

    #[test]
    fn fristen() {
        for (k, vorgabe) in [
            ("aufsicht.freigabefrist_ms", 60_000),
            ("aufsicht.einloesefrist_ms", 300_000),
        ] {
            let x = eintrag(k).expect("key");
            assert_eq!(x.bereich, Bereich::Admin, "{k}");
            assert_eq!(x.richtung, Richtung::NurFirma, "{k}");
            assert!(x.erlaubt_auf(Platz::Firma), "{k}");
            assert!(!x.erlaubt_auf(Platz::Gruppe), "{k}");
            assert!(!x.erlaubt_auf(Platz::Nutzer), "{k}");
            assert_eq!(x.vorgabe.wert(), json!(vorgabe), "{k}");
            assert!(gueltig(k, &json!(1)), "{k}");
            assert!(gueltig(k, &json!(86_400_000)), "{k}");
            for w in [
                json!(0),
                json!(86_400_001),
                json!(-1),
                json!(60_000.0),
                json!("60000"),
                json!(null),
            ] {
                assert!(!gueltig(k, &w), "{k} {w}");
            }
        }
    }

    #[test]
    fn grenzen() {
        let g = |w: Value| gueltig("effort.grenzen", &w);
        assert!(g(json!([
            {"harness": "copilot", "erlaubt": ["low"]},
            {"harness": "copilot", "klasse": "intern", "erlaubt": ["none"]},
            {"harness": "pi", "modell": "qwen3:8b", "erlaubt": ["off", "low"]},
            {"harness": "claude", "erlaubt": ["low", "medium", "high", "xhigh", "max"]}
        ])));
        for w in [
            json!({}),
            json!([1]),
            json!([{"harness": "copilot"}]),
            json!([{"erlaubt": ["low"]}]),
            json!([{"harness": "vi", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "erlaubt": ["none"]}]),
            json!([{"harness": "claude", "erlaubt": []}]),
            json!([{"harness": "claude", "erlaubt": ["low", "low"]}]),
            json!([{"harness": "claude", "erlaubt": "low"}]),
            json!([{"harness": "claude", "klasse": "geheim", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "klasse": 1, "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "modell": "a b", "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "modell": 1, "erlaubt": ["low"]}]),
            json!([{"harness": "claude", "erlaubt": ["low"], "route": "r"}]),
            json!([{"harness": "claude", "erlaubt": ["low"]}, {"harness": "claude", "erlaubt": ["max"]}]),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
        // contract 2, entry `vorgabe`: optional, a value of the harness, need not stand in `erlaubt`
        assert!(g(json!([
            {"harness": "copilot", "erlaubt": ["none", "low"], "vorgabe": "none"},
            {"harness": "claude", "erlaubt": ["low"], "vorgabe": "max"},
            {"harness": "pi", "erlaubt": ["off"], "vorgabe": "off"}
        ])));
        for w in [
            json!([{"harness": "claude", "erlaubt": ["low"], "vorgabe": "none"}]),
            json!([{"harness": "pi", "erlaubt": ["off"], "vorgabe": "none"}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": "ultra"}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": null}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": 1}]),
            json!([{"harness": "copilot", "erlaubt": ["low"], "vorgabe": ["low"]}]),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
        let viele: Vec<Value> = (0..65)
            .map(|i| json!({"harness": "pi", "modell": format!("m{i}"), "erlaubt": ["off"]}))
            .collect();
        assert!(g(Value::Array(viele[..64].to_vec())));
        assert!(!g(Value::Array(viele)));
    }

    #[test]
    fn opencode_ist_ein_harness_des_katalogs() {
        assert!(gueltig("harnesses", &json!({"intern": ["opencode", "pi"]})));
        assert!(gueltig(
            "effort.grenzen",
            &json!([
                {"harness": "opencode", "erlaubt": ["none", "minimal", "low", "medium", "high", "xhigh", "max"]},
                {"harness": "opencode", "klasse": "intern", "erlaubt": ["none"]},
                {"harness": "opencode", "modell": "qwen3:8b", "erlaubt": ["low"]}
            ])
        ));
        // `off` is a value of pi, `ultra` of no harness
        for w in [
            json!([{"harness": "opencode", "erlaubt": ["off"]}]),
            json!([{"harness": "opencode", "erlaubt": ["ultra"]}]),
            json!([{"harness": "opencode", "erlaubt": ["none"]}, {"harness": "opencode", "erlaubt": ["low"]}]),
        ] {
            assert!(!gueltig("effort.grenzen", &w), "{w}");
        }
        assert!(!gueltig(
            "harnesses",
            &json!({"intern": ["opencode", "opencode"]})
        ));
    }

    #[test]
    fn gruppennamen() {
        let gruppen = vec![("g-eins".to_owned(), vec![]), ("g-zwei".to_owned(), vec![])];
        let n = |l: &[(&str, &str)]| -> Vec<(String, String)> {
            l.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        assert!(gruppennamen_gut(&[], &gruppen));
        assert!(gruppennamen_gut(
            &n(&[("g-eins", "Gruppe Entwicklung"), ("g-zwei", "Vertrieb")]),
            &gruppen
        ));
        // exactly 64 characters count by characters, not by bytes
        assert!(gruppennamen_gut(
            &n(&[("g-eins", &"\u{e4}".repeat(64))]),
            &gruppen
        ));
        assert!(gruppennamen_gut(&n(&[("g-eins", "\u{80}")]), &gruppen));
        for schlecht in [
            n(&[("g-drei", "Es gibt sie nicht")]),
            n(&[("G Eins", "Entwicklung")]),
            n(&[("g-eins", "")]),
            n(&[("g-eins", &"x".repeat(65))]),
            n(&[("g-eins", &"\u{e4}".repeat(65))]),
            n(&[("g-eins", "Ent\nwicklung")]),
            n(&[("g-eins", "Ent\u{1f}wicklung")]),
            n(&[("g-eins", "Ent\u{7f}wicklung")]),
            n(&[("g-eins", "Vertrieb"), ("g-zwei", "Vertrieb")]),
        ] {
            assert!(!gruppennamen_gut(&schlecht, &gruppen), "{schlecht:?}");
        }
        // case counts: two names that differ only in case are two names
        assert!(gruppennamen_gut(
            &n(&[("g-eins", "Vertrieb"), ("g-zwei", "vertrieb")]),
            &gruppen
        ));
        // the limit of 256 entries comes before the check of each entry
        let viele: Vec<(String, String)> = (0..257)
            .map(|i| (format!("g-{i}"), format!("n{i}")))
            .collect();
        let alle: Vec<(String, Vec<String>)> =
            viele.iter().map(|(g, _)| (g.clone(), vec![])).collect();
        assert!(gruppennamen_gut(&viele[..256], &alle));
        assert!(!gruppennamen_gut(&viele, &alle));
    }

    #[test]
    fn gate_zeilen() {
        let s = eintrag(GATE_SPERRLISTE).expect("key");
        assert_eq!(
            (s.bereich, s.richtung, s.vorgabe.wert()),
            (Bereich::Admin, Richtung::Vereinigung, json!([]))
        );
        assert!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer]
                .iter()
                .all(|p| s.erlaubt_auf(*p))
        );
        let m = eintrag(GATE_MCP).expect("key");
        assert_eq!(
            (m.bereich, m.richtung, m.vorgabe.wert()),
            (Bereich::Admin, Richtung::NurFirma, json!([]))
        );
        assert!(m.erlaubt_auf(Platz::Firma));
        assert!(!m.erlaubt_auf(Platz::Gruppe) && !m.erlaubt_auf(Platz::Nutzer));
        // no key switches the gate off or loosens it (gate 5.4, A02)
        for k in ["gate.aus", "gate.erlauben", "gate", "gate.regeln"] {
            assert!(eintrag(k).is_none(), "{k}");
        }
    }

    #[test]
    fn sperreintraege() {
        for gut in [
            "sudo",
            "git push",
            "git  push",
            "git\tpush",
            " a",
            "~",
            "!",
            "echo \"x\" \\",
            &"a".repeat(256),
        ] {
            assert!(ist_sperreintrag(gut), "{gut:?}");
        }
        for schlecht in [
            "",
            " ",
            "\t",
            " \t ",
            "a\nb",
            "a\rb",
            "a\u{1}",
            "a\u{1f}",
            "a\u{7f}",
            "sud\u{f6}",
            "a\u{80}",
            &"a".repeat(257),
        ] {
            assert!(!ist_sperreintrag(schlecht), "{schlecht:?}");
        }
    }

    #[test]
    fn gate_listen() {
        let s = |w: Value| gueltig(GATE_SPERRLISTE, &w);
        assert!(s(json!([])));
        assert!(s(json!(["git push", "git  push", "sudo"])));
        for w in [
            json!(null),
            json!("sudo"),
            json!({"sudo": true}),
            json!([1]),
            json!([null]),
            json!([""]),
            json!(["  "]),
            json!(["a\nb"]),
            json!(["sud\u{f6}"]),
            json!(["sudo", "sudo"]),
        ] {
            assert!(!s(w.clone()), "{w}");
        }
        let viele: Vec<String> = (0..=SPERRLISTE_MAX).map(|i| format!("b{i}")).collect();
        assert!(s(json!(viele[..SPERRLISTE_MAX])));
        assert!(!s(json!(viele)));
        let m = |w: Value| gueltig(GATE_MCP, &w);
        assert!(m(json!([])));
        assert!(m(json!(["tickets", "wiki", "0.a_b-c"])));
        for w in [
            json!(null),
            json!("tickets"),
            json!(["Tickets"]),
            json!(["-a"]),
            json!([&"a".repeat(65)]),
            json!(["tickets", "tickets"]),
            json!([1]),
        ] {
            assert!(!m(w.clone()), "{w}");
        }
        let server: Vec<String> = (0..=SERVER_MAX).map(|i| format!("s{i}")).collect();
        assert!(m(json!(server[..SERVER_MAX])));
        assert!(!m(json!(server)));
    }

    #[test]
    fn kosten_zeilen() {
        let p = eintrag(KOSTEN_PREISE).expect("key");
        assert_eq!(
            (p.bereich, p.richtung, p.typ, p.vorgabe.wert()),
            (Bereich::Admin, Richtung::NurFirma, Typ::Preise, json!({}))
        );
        let m = eintrag(KOSTEN_MITSCHREIBEN).expect("key");
        // A85 names the default "an" itself (15.1, 15.16)
        assert_eq!(
            (m.bereich, m.richtung, m.typ, m.vorgabe.wert()),
            (
                Bereich::Admin,
                Richtung::NurFirma,
                Typ::Schalter,
                json!(true)
            )
        );
        assert_eq!(Vorgabe::An.wert(), json!(true));
        for e in [p, m] {
            assert!(e.erlaubt_auf(Platz::Firma));
            assert!(!e.erlaubt_auf(Platz::Gruppe) && !e.erlaubt_auf(Platz::Nutzer));
        }
        let s = |w: Value| gueltig(KOSTEN_MITSCHREIBEN, &w);
        assert!(s(json!(true)) && s(json!(false)));
        assert!(!s(json!(null)) && !s(json!("an")) && !s(json!(1)));
    }

    #[test]
    fn modellwahl_zeilen() {
        let st = eintrag(MODELLWAHL_STUFEN).expect("key");
        assert_eq!(
            (st.bereich, st.richtung, st.typ, st.vorgabe.wert()),
            (Bereich::Admin, Richtung::NurFirma, Typ::Stufen, json!([]))
        );
        let np = eintrag(MODELLWAHL_NACH_PREIS).expect("key");
        // A87: the default is off
        assert_eq!(
            (np.bereich, np.richtung, np.typ, np.vorgabe.wert()),
            (
                Bereich::Admin,
                Richtung::NurFirma,
                Typ::Schalter,
                json!(false)
            )
        );
        for e in [st, np] {
            assert!(e.erlaubt_auf(Platz::Firma));
            assert!(!e.erlaubt_auf(Platz::Gruppe) && !e.erlaubt_auf(Platz::Nutzer));
        }
        let s = |w: Value| gueltig(MODELLWAHL_NACH_PREIS, &w);
        assert!(s(json!(true)) && s(json!(false)));
        assert!(!s(json!(null)) && !s(json!("an")) && !s(json!(1)));
        // a switch of this kind loosens with every change (no entry of STRENGER_AN or LOCKER_AN)
        assert!(lockert_firma(np, None, Some(&json!(true))));
        assert!(lockert_firma(np, Some(&json!(true)), None));
        assert!(!lockert_firma(np, None, Some(&json!(false))));
    }

    fn stufe_json(name: &str, paare: &[(&str, &str)]) -> Value {
        let e: Vec<Value> = paare
            .iter()
            .map(|(r, m)| json!({"route": r, "modell": m}))
            .collect();
        json!({"name": name, "eintraege": e})
    }

    #[test]
    fn stufen_formen() {
        let g = |w: Value| gueltig(MODELLWAHL_STUFEN, &w);
        let lang128 = "x".repeat(128);
        let lang129 = "x".repeat(129);
        let eins = stufe_json("alpha", &[("r1", "m1"), ("r1", "m2")]);
        let zwei = stufe_json("beta", &[("r2", "m3")]);
        // the default, one stage, two stages, the same model on two routes, the limits of each name
        assert!(g(json!([])));
        assert!(g(json!([eins.clone()])));
        assert!(g(json!([eins.clone(), zwei.clone()])));
        assert!(g(json!([stufe_json("s", &[("r1", "m"), ("r2", "m")])])));
        assert!(g(json!([stufe_json(
            "0.a_b-c",
            &[("r", lang128.as_str())]
        )])));
        assert!(g(json!([stufe_json(
            &format!("a{}", "b".repeat(63)),
            &[("r", "m")]
        )])));
        let sechzehn: Vec<Value> = (0..STUFEN_MAX)
            .map(|i| stufe_json(&format!("s{i}"), &[("r", format!("m{i}").as_str())]))
            .collect();
        assert!(g(json!(sechzehn)));
        let paare: Vec<(String, String)> = (0..STUFENEINTRAEGE_MAX)
            .map(|i| ("r".to_owned(), format!("m{i}")))
            .collect();
        let ref_paare: Vec<(&str, &str)> = paare
            .iter()
            .map(|(r, m)| (r.as_str(), m.as_str()))
            .collect();
        assert!(g(json!([stufe_json("s", &ref_paare)])));
        // each field broken alone
        let mut siebzehn = sechzehn.clone();
        siebzehn.push(stufe_json("s16", &[("r", "m16")]));
        let mut zu_viele = ref_paare.clone();
        zu_viele.push(("r", "m16"));
        for w in [
            json!(null),
            json!({}),
            json!("alpha"),
            json!([null]),
            json!(["alpha"]),
            json!(siebzehn),
            // the name
            json!([stufe_json("", &[("r", "m")])]),
            json!([stufe_json("Alpha", &[("r", "m")])]),
            json!([stufe_json("-a", &[("r", "m")])]),
            json!([stufe_json("a b", &[("r", "m")])]),
            json!([stufe_json(&format!("a{}", "b".repeat(64)), &[("r", "m")])]),
            json!([{"name": 1, "eintraege": [{"route": "r", "modell": "m"}]}]),
            // the entries
            json!([stufe_json("s", &[])]),
            json!([stufe_json("s", &zu_viele)]),
            json!([{"name": "s", "eintraege": {"route": "r", "modell": "m"}}]),
            json!([{"name": "s", "eintraege": [null]}]),
            json!([{"name": "s", "eintraege": ["r"]}]),
            json!([stufe_json("s", &[("R", "m")])]),
            json!([stufe_json("s", &[("", "m")])]),
            json!([stufe_json("s", &[("r", "")])]),
            json!([stufe_json("s", &[("r", "m m")])]),
            json!([stufe_json("s", &[("r", lang129.as_str())])]),
            json!([{"name": "s", "eintraege": [{"route": "r"}]}]),
            json!([{"name": "s", "eintraege": [{"modell": "m"}]}]),
            json!([{"name": "s", "eintraege": [{"route": "r", "modell": 1}]}]),
            json!([{"name": "s", "eintraege": [{"route": 1, "modell": "m"}]}]),
            // a key too many or too few
            json!([{"name": "s", "eintraege": [{"route": "r", "modell": "m", "x": 1}]}]),
            json!([{"name": "s", "eintraege": [{"route": "r", "modell": "m"}], "x": 1}]),
            json!([{"name": "s"}]),
            json!([{"eintraege": [{"route": "r", "modell": "m"}]}]),
            // a name twice, a pair twice in one stage, a pair in two stages
            json!([
                stufe_json("s", &[("r", "m")]),
                stufe_json("s", &[("r", "n")])
            ]),
            json!([stufe_json("s", &[("r", "m"), ("r", "m")])]),
            json!([
                stufe_json("s", &[("r", "m")]),
                stufe_json("t", &[("r", "m")])
            ]),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
    }

    #[test]
    fn stufen_firmenwert_und_form_ohne_klassen() {
        // the company default and the write helper take the key like any key of the area `admin` on the level `firma`
        assert!(wert_der_form(
            eintrag(MODELLWAHL_STUFEN).expect("key"),
            &json!([stufe_json("alpha", &[("r1", "m1")])])
        ));
        assert!(!wert_der_form(
            eintrag(MODELLWAHL_STUFEN).expect("key"),
            &json!(null)
        ));
        assert_eq!(
            klassen_im_wert(eintrag(MODELLWAHL_STUFEN).expect("key"), &json!([])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn waehrungen() {
        for gut in ["EUR", "USD", "AAA", "ZZZ"] {
            assert!(ist_waehrung(gut), "{gut}");
        }
        for schlecht in [
            "", "EU", "EURO", "eur", "Eur", "E1R", "E R", "\u{c4}U", "EU@", "EU[",
        ] {
            assert!(!ist_waehrung(schlecht), "{schlecht:?}");
        }
    }

    /// A valid value of `kosten.preise` with `routen` replaced.
    #[allow(clippy::needless_pass_by_value)]
    fn preise(routen: Value) -> Value {
        json!({"waehrung": "EUR", "einheit": 9, "routen": routen})
    }

    #[allow(clippy::needless_pass_by_value)]
    fn modell(name: &str, ein: Value, aus: Value) -> Value {
        json!({"modell": name, "preis_ein": ein, "preis_aus": aus})
    }

    #[test]
    fn preise_formen() {
        let g = |w: Value| gueltig(KOSTEN_PREISE, &w);
        let a = modell("cloud-a/modell-a", json!(3000), json!(15000));
        // the default, no route, the limits of each field
        assert!(g(json!({})));
        assert!(g(preise(json!({}))));
        assert!(g(preise(json!({"cloud-a": [a.clone()]}))));
        assert!(g(
            json!({"waehrung": "USD", "einheit": 0, "routen": {"r": [modell("m", json!(0), json!(0))]}})
        ));
        assert!(g(preise(
            json!({"r": [modell("m", json!(1_000_000), json!(1_000_000))]})
        )));
        assert!(g(preise(
            json!({"0.a_b-c": [modell(&"x".repeat(128), json!(1), json!(2))]})
        )));
        let sechzehn: Vec<Value> = (0..PREISMODELLE_MAX)
            .map(|i| modell(&format!("m{i}"), json!(i), json!(i)))
            .collect();
        assert!(g(preise(json!({ "r": sechzehn }))));
        let routen = |n: usize| -> Value {
            Value::Object(
                (0..n)
                    .map(|i| (format!("r{i:02}"), json!([a.clone()])))
                    .collect(),
            )
        };
        assert!(g(preise(routen(PREISROUTEN_MAX))));
        // each field broken alone
        let mut siebzehn = sechzehn.clone();
        siebzehn.push(modell("m16", json!(1), json!(1)));
        for w in [
            json!(null),
            json!([]),
            json!("EUR"),
            json!({"waehrung": "eur", "einheit": 9, "routen": {}}),
            json!({"waehrung": "EURO", "einheit": 9, "routen": {}}),
            json!({"waehrung": 978, "einheit": 9, "routen": {}}),
            json!({"waehrung": "EUR", "einheit": 10, "routen": {}}),
            json!({"waehrung": "EUR", "einheit": -1, "routen": {}}),
            json!({"waehrung": "EUR", "einheit": 9.0, "routen": {}}),
            json!({"waehrung": "EUR", "einheit": "9", "routen": {}}),
            json!({"waehrung": "EUR", "einheit": 9, "routen": []}),
            json!({"waehrung": "EUR", "einheit": 9}),
            json!({"waehrung": "EUR", "routen": {}}),
            json!({"einheit": 9, "routen": {}}),
            json!({"waehrung": "EUR", "einheit": 9, "routen": {}, "x": 1}),
            preise(json!({"r": []})),
            preise(json!({"r": a.clone()})),
            preise(json!({"r": [1]})),
            preise(json!({"R": [a.clone()]})),
            preise(json!({"-r": [a.clone()]})),
            preise(json!({"r": [a.clone(), a.clone()]})),
            preise(json!({ "r": siebzehn })),
            preise(routen(PREISROUTEN_MAX + 1)),
            preise(json!({"r": [modell("m", json!(-1), json!(0))]})),
            preise(json!({"r": [modell("m", json!(0), json!(-1))]})),
            preise(json!({"r": [modell("m", json!(1_000_001), json!(0))]})),
            preise(json!({"r": [modell("m", json!(0), json!(1_000_001))]})),
            preise(json!({"r": [modell("m", json!(1.5), json!(0))]})),
            preise(json!({"r": [modell("m", json!(0), json!(3000.0))]})),
            preise(json!({"r": [modell("m", json!("1"), json!(0))]})),
            preise(json!({"r": [modell("a b", json!(1), json!(1))]})),
            preise(json!({"r": [modell("", json!(1), json!(1))]})),
            preise(json!({"r": [{"modell": 5, "preis_ein": 1, "preis_aus": 1}]})),
            preise(json!({"r": [{"modell": "m", "preis_ein": 1}]})),
            preise(json!({"r": [{"preis_ein": 1, "preis_aus": 1}]})),
            preise(
                json!({"r": [{"modell": "m", "preis_ein": 1, "preis_aus": 1, "anbieter": "x"}]}),
            ),
        ] {
            assert!(!g(w.clone()), "{w}");
        }
        // the same model in two routes is no double
        assert!(g(preise(json!({"r": [a.clone()], "s": [a.clone()]}))));
    }

    #[test]
    fn auswertung_zeilen() {
        for (k, vorgabe) in [
            (KOSTEN_AUSWERTUNG, json!(false)),
            (KOSTEN_BUDGETS, json!([])),
            (KOSTEN_KUNDEN, json!({})),
        ] {
            let x = eintrag(k).expect("key");
            assert_eq!(
                (x.bereich, x.richtung, x.vorgabe.wert()),
                (Bereich::Admin, Richtung::NurFirma, vorgabe),
                "{k}"
            );
            assert!(x.erlaubt_auf(Platz::Firma), "{k}");
            assert!(!x.erlaubt_auf(Platz::Gruppe), "{k}");
            assert!(!x.erlaubt_auf(Platz::Nutzer), "{k}");
            assert!(!gueltig(k, &json!(null)), "{k}");
        }
        assert!(gueltig(KOSTEN_AUSWERTUNG, &json!(true)));
        assert!(!gueltig(KOSTEN_AUSWERTUNG, &json!("an")));
        assert_eq!(Budgetart::Kunde.text(), "kunde");
        assert_eq!(Budgetart::Projekt.text(), "projekt");
        assert!(Budgetart::Kunde < Budgetart::Projekt);
    }

    #[test]
    fn budgets() {
        let b = |w: Value| gueltig(KOSTEN_BUDGETS, &w);
        assert!(b(json!([])));
        assert!(b(json!([
            {"projekt": "p-eins", "grenze": 1},
            {"kunde": "k-eins", "grenze": GRENZE_MAX},
            {"kunde": "p-eins", "grenze": 500}
        ])));
        assert_eq!(GRENZE_MAX, 10_i64.pow(15));
        assert_eq!(
            budget(&json!({"grenze": 7, "kunde": "k"})),
            Some((Budgetart::Kunde, "k", 7))
        );
        assert_eq!(
            budget(&json!({"projekt": "p", "grenze": 9})),
            Some((Budgetart::Projekt, "p", 9))
        );
        for w in [
            json!(null),
            json!({}),
            json!({"projekt": "p", "grenze": 1}),
            json!([null]),
            json!(["p"]),
            json!([{"projekt": "p", "kunde": "k", "grenze": 1}]),
            json!([{"grenze": 1}]),
            json!([{"projekt": "p"}]),
            json!([{"projekt": "p", "grenze": 1, "schwelle": 1}]),
            json!([{"projekt": "p", "schwelle": 1}]),
            json!([{"projekt": "p", "kunde": "k"}]),
            json!([{"projekt": "p", "grenze": 0}]),
            json!([{"projekt": "p", "grenze": -1}]),
            json!([{"projekt": "p", "grenze": GRENZE_MAX + 1}]),
            json!([{"projekt": "p", "grenze": 1.0}]),
            json!([{"projekt": "p", "grenze": 1.5}]),
            json!([{"projekt": "p", "grenze": "1"}]),
            json!([{"projekt": "p", "grenze": u64::MAX}]),
            json!([{"projekt": "P", "grenze": 1}]),
            json!([{"kunde": "-k", "grenze": 1}]),
            json!([{"kunde": 1, "grenze": 1}]),
            json!([{"projekt": null, "grenze": 1}]),
            json!([{"projekt": "p", "grenze": 1}, {"projekt": "p", "grenze": 2}]),
            json!([{"kunde": "k", "grenze": 1}, {"kunde": "k", "grenze": 1}]),
        ] {
            assert!(!b(w.clone()), "{w}");
        }
        let viele: Vec<Value> = (0..=BUDGETS_MAX)
            .map(|i| json!({"projekt": format!("p{i}"), "grenze": 1}))
            .collect();
        assert!(b(Value::Array(viele[..BUDGETS_MAX].to_vec())));
        assert!(!b(Value::Array(viele)));
    }

    #[test]
    fn kunden() {
        let k = |w: Value| gueltig(KOSTEN_KUNDEN, &w);
        assert!(k(json!({})));
        assert!(k(
            json!({"p-eins": "k-eins", "p-zwei": "k-eins", "0.a_b": "k"})
        ));
        for w in [
            json!(null),
            json!([]),
            json!([["p", "k"]]),
            json!({"P": "k"}),
            json!({"p": "K"}),
            json!({"p": ""}),
            json!({"": "k"}),
            json!({"p": "-k"}),
            json!({"p": 1}),
            json!({"p": null}),
            json!({"p": ["k"]}),
            json!({ "p".repeat(65): "k" }),
        ] {
            assert!(!k(w.clone()), "{w}");
        }
        let viele: Map<String, Value> = (0..=KUNDEN_MAX)
            .map(|i| (format!("p{i}"), json!("k")))
            .collect();
        let mut genug = viele.clone();
        genug.remove("p0");
        assert_eq!(genug.len(), KUNDEN_MAX);
        assert!(k(Value::Object(genug)));
        assert!(!k(Value::Object(viele)));
    }

    #[test]
    fn leseklassen() {
        let p = "ps_00000000000000000000000000000c01";
        let l = |w: Value| gueltig(LESEKLASSEN, &w);
        assert!(l(json!([])));
        assert!(l(json!([
            {"ebene": "gruppe", "wer": "g-eins", "klasse": "intern"},
            {"ebene": "nutzer", "wer": p, "klasse": "oeffentlich"}
        ])));
        for w in [
            json!(null),
            json!({}),
            json!([null]),
            json!([{"ebene": "gruppe", "wer": "g-zwei", "klasse": "intern"}]),
            json!([{"ebene": "nutzer", "wer": "konto-beispiel", "klasse": "intern"}]),
            json!([{"ebene": "rolle", "wer": p, "klasse": "intern"}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "Intern"}]),
            json!([{"ebene": "nutzer", "wer": p}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "intern", "kunden": []}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": null}]),
            json!([{"ebene": "nutzer", "wer": p, "klasse": "intern"}, {"ebene": "nutzer", "wer": p, "klasse": "intern"}]),
        ] {
            assert!(!l(w.clone()), "{w}");
        }
    }

    fn mk(anbieter: &str, modell: Option<&str>, klassen: &[&str]) -> Value {
        let mut o = json!({"anbieter": anbieter, "klassen": klassen});
        if let Some(m) = modell {
            o["modell"] = json!(m);
        }
        o
    }

    #[test]
    fn modellklassen_zeile() {
        let e = eintrag(MODELLKLASSEN).expect("key");
        assert_eq!(
            (e.bereich, e.richtung, e.typ, e.vorgabe.wert()),
            (
                Bereich::Admin,
                Richtung::Schnitt,
                Typ::Modellklassen,
                json!([])
            )
        );
        assert!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer]
                .iter()
                .all(|p| e.erlaubt_auf(*p))
        );
    }

    #[test]
    fn modellklassen_formen() {
        let g = |w: Value| gueltig(MODELLKLASSEN, &w);
        assert!(g(json!([])));
        assert!(g(json!([
            mk("anb-a", None, &["oeffentlich", "kundendaten"]),
            mk("anb-a", Some("m:1/x@y+z"), &[]),
            mk("anb-b", Some("m:1/x@y+z"), &["intern"])
        ])));
        assert_eq!(
            modellklasse(
                &mk("a", Some("m"), &["kundendaten", "oeffentlich"]),
                &klassen()
            ),
            Some(("a", Some("m"), vec![0, 2]))
        );
        let viele: Vec<Value> = (0..=MODELLKLASSEN_MAX)
            .map(|i| mk("a", Some(&format!("m{i}")), &[]))
            .collect();
        assert!(g(json!(viele[..MODELLKLASSEN_MAX])));
        assert!(!g(json!(viele)));
        for schlecht in [
            json!({}),
            json!(null),
            json!(["a"]),
            json!([mk("a", None, &[]), mk("a", None, &["intern"])]),
            json!([mk("a", Some("m"), &[]), mk("a", Some("m"), &[])]),
            json!([{"klassen": []}]),
            json!([{"anbieter": "a"}]),
            json!([{"anbieter": "a", "klassen": [], "modell": null}]),
            json!([{"anbieter": "a", "klassen": [], "route": "r"}]),
            json!([{"anbieter": "a", "klassen": "intern"}]),
            json!([mk("A", None, &[])]),
            json!([mk("-a", None, &[])]),
            json!([mk("a", Some(""), &[])]),
            json!([mk("a", Some("m n"), &[])]),
            json!([mk("a", None, &["geheim"])]),
            json!([mk("a", None, &["intern", "intern"])]),
            json!([{"anbieter": "a", "klassen": [1]}]),
            json!([{"anbieter": 1, "klassen": []}]),
        ] {
            assert!(!g(schlecht.clone()), "{schlecht}");
        }
    }

    fn mf(anbieter: &str, modell: Option<&str>, frei: bool) -> Value {
        match modell {
            Some(m) => json!({"anbieter": anbieter, "modell": m, "freigegeben": frei}),
            None => {
                json!({"anbieter": anbieter, "neue_modelle": if frei { "sofort" } else { "nach_freigabe" }})
            }
        }
    }

    #[test]
    fn modellfreigabe_zeile() {
        let e = eintrag(MODELLFREIGABE).expect("key");
        assert_eq!(
            (e.bereich, e.richtung, e.typ, e.vorgabe.wert()),
            (
                Bereich::Admin,
                Richtung::Schnitt,
                Typ::Modellfreigabe,
                json!([])
            )
        );
        assert!(
            [Platz::Firma, Platz::Gruppe, Platz::Nutzer]
                .iter()
                .all(|p| e.erlaubt_auf(*p))
        );
        assert_eq!(NEUE_MODELLE, ["sofort", "nach_freigabe"]);
    }

    #[test]
    fn modellfreigabe_formen() {
        let g = |w: Value| gueltig(MODELLFREIGABE, &w);
        assert!(g(json!([])));
        assert!(g(json!([
            mf("anb-a", None, true),
            mf("anb-a", Some("m:1/x@y+z"), false),
            mf("anb-b", Some("m:1/x@y+z"), true),
            mf("anb-b", None, false)
        ])));
        assert_eq!(
            freigabeeintrag(&mf("a", None, true)),
            Some(("a", None, true))
        );
        assert_eq!(
            freigabeeintrag(&mf("a", None, false)),
            Some(("a", None, false))
        );
        assert_eq!(
            freigabeeintrag(&mf("a", Some("m"), true)),
            Some(("a", Some("m"), true))
        );
        let viele: Vec<Value> = (0..=MODELLFREIGABE_MAX)
            .map(|i| mf("a", Some(&format!("m{i}")), true))
            .collect();
        assert!(g(json!(viele[..MODELLFREIGABE_MAX])));
        assert!(!g(json!(viele)));
        for schlecht in [
            json!({}),
            json!(null),
            json!(["a"]),
            json!([mf("a", None, true), mf("a", None, false)]),
            json!([mf("a", Some("m"), true), mf("a", Some("m"), true)]),
            json!([{"anbieter": "a"}]),
            json!([{"neue_modelle": "sofort"}]),
            json!([{"anbieter": "a", "neue_modelle": "immer"}]),
            json!([{"anbieter": "a", "neue_modelle": true}]),
            json!([{"anbieter": "a", "neue_modelle": "sofort", "modell": "m"}]),
            json!([{"anbieter": "a", "neue_modelle": "sofort", "route": "r"}]),
            json!([{"anbieter": "a", "freigegeben": true}]),
            json!([{"anbieter": "a", "modell": "m"}]),
            json!([{"anbieter": "a", "modell": "m", "freigegeben": "ja"}]),
            json!([{"anbieter": "a", "modell": null, "freigegeben": true}]),
            json!([{"anbieter": "a", "modell": "m", "freigegeben": true, "klassen": []}]),
            json!([mf("A", None, true)]),
            json!([mf("-a", Some("m"), true)]),
            json!([mf("a", Some(""), true)]),
            json!([mf("a", Some("m n"), true)]),
            json!([{"anbieter": 1, "neue_modelle": "sofort"}]),
        ] {
            assert!(!g(schlecht.clone()), "{schlecht}");
        }
    }

    #[test]
    fn modellfreigabe_lookup_and_loosening() {
        let l = [
            ("a", None, true),
            ("a", Some("m"), false),
            ("b", Some("n"), true),
        ];
        assert!(
            freigegeben_in(&l, "a", Some("x")),
            "the provider releases a new model"
        );
        assert!(
            !freigegeben_in(&l, "a", Some("m")),
            "the entry of the model beats the provider"
        );
        assert!(freigegeben_in(&l, "b", Some("n")));
        assert!(
            !freigegeben_in(&l, "b", Some("x")),
            "without an entry of the provider: nach_freigabe"
        );
        assert!(
            !freigegeben_in(&l, "c", Some("n")),
            "the same model at another provider"
        );
        assert!(freigegeben_in(&l, "a", None));
        assert!(!freigegeben_in(&l, "b", None));
        let e = eintrag(MODELLFREIGABE).expect("key");
        let lockert = |alt: Value, neu: Value| lockert_firma(e, Some(&alt), Some(&neu));
        let alt = json!([mf("a", None, false), mf("a", Some("m"), true)]);
        assert!(lockert(
            alt.clone(),
            json!([mf("a", None, true), mf("a", Some("m"), true)])
        ));
        assert!(lockert(
            alt.clone(),
            json!([
                mf("a", None, false),
                mf("a", Some("m"), true),
                mf("b", Some("n"), true)
            ])
        ));
        assert!(
            !lockert(alt.clone(), json!([mf("a", None, false)])),
            "a release that goes narrows"
        );
        assert!(!lockert(
            alt.clone(),
            json!([mf("a", None, false), mf("a", Some("m"), false)])
        ));
        assert!(!lockert(
            alt.clone(),
            json!([mf("a", Some("m"), true), mf("b", Some("n"), false)])
        ));
        assert!(
            lockert(
                json!([mf("a", None, true), mf("a", Some("m"), false)]),
                json!([mf("a", None, true)])
            ),
            "a withdrawal that goes while the provider has sofort"
        );
        assert!(lockert(alt, json!("kaputt")));
    }

    #[test]
    fn freitext_und_datum() {
        assert!(ist_freitext("a", 3));
        assert!(ist_freitext(" a ", 3));
        assert!(ist_freitext(&"ä".repeat(256), 512));
        assert!(!ist_freitext(&"a".repeat(513), 512));
        assert!(ist_freitext(&"a".repeat(512), 512));
        assert!(!ist_freitext("", 3));
        assert!(!ist_freitext("   ", 3));
        assert!(!ist_freitext("a\nb", 3));
        assert!(!ist_freitext("a\u{1f}", 3));
        assert!(!ist_freitext("a\u{7f}", 3));
        assert!(ist_freitext("a~", 3));
        for d in [
            "2024-02-29",
            "2000-02-29",
            "2026-12-31",
            "0001-01-01",
            "2026-04-30",
            "2026-01-31",
        ] {
            assert!(ist_datum(d), "{d}");
        }
        for d in [
            "2026-02-29",
            "1900-02-29",
            "2026-04-31",
            "0000-01-01",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "2026-01-32",
            "2026-1-01",
            "2026-01-011",
            "2026/01/01",
            "2026-0a-01",
            "20260-1-01",
            "2026-01+01",
        ] {
            assert!(!ist_datum(d), "{d}");
        }
    }

    #[test]
    fn kennzeichnung_und_pflege() {
        let k = |w: Value| gueltig(KI_KENNZEICHNUNG, &w);
        assert!(k(json!({})));
        assert!(k(
            json!({"k-a": {"an": true, "text": "T", "orte": ["doku", "quelltext"]}})
        ));
        assert!(k(json!({"k-a": {"an": false, "text": "T", "orte": []}})));
        let viele = |n: usize| -> Value {
            (0..n)
                .map(|i| {
                    (
                        format!("k{i}"),
                        json!({"an": false, "text": "T", "orte": []}),
                    )
                })
                .collect::<Map<String, Value>>()
                .into()
        };
        assert!(k(viele(KENNZEICHNUNG_KUNDEN_MAX)));
        assert!(!k(viele(KENNZEICHNUNG_KUNDEN_MAX + 1)));
        for w in [
            json!([]),
            json!({"K": {"an": true, "text": "T", "orte": ["doku"]}}),
            json!({"k": {"an": true, "text": "T", "orte": []}}),
            json!({"k": {"an": 1, "text": "T", "orte": ["doku"]}}),
            json!({"k": {"an": true, "text": "", "orte": ["doku"]}}),
            json!({"k": {"an": true, "text": "a".repeat(513), "orte": ["doku"]}}),
            json!({"k": {"an": true, "text": "T", "orte": ["doku", "doku"]}}),
            json!({"k": {"an": true, "text": "T", "orte": ["web"]}}),
            json!({"k": {"an": true, "text": "T", "orte": "doku"}}),
            json!({"k": {"an": true, "text": "T"}}),
            json!({"k": {"an": true, "text": "T", "orte": ["doku"], "x": 1}}),
            json!({"k": true}),
        ] {
            assert!(!k(w.clone()), "{w}");
        }
        assert!(k(
            json!({"k": {"an": true, "text": "a".repeat(512), "orte": ["doku"]}})
        ));
        let p = |w: Value| gueltig(INVENTAR_PFLEGE, &w);
        assert!(p(json!([])));
        assert!(p(json!([
            {"art": "route", "name": "r", "zweck": "Z", "verantwortlich": "it-betrieb", "status": "aktiv",
             "pruefdatum": "2026-11-30"},
            {"art": "modell", "name": "r"}, {"art": "harness", "name": "pi"}, {"art": "mcp", "name": "t"},
            {"art": "modell", "name": "qwen3:8b", "status": "ausser_betrieb"}, {"art": "route", "name": "s", "status": "in_pruefung"}
        ])));
        let liste = |n: usize| -> Value {
            (0..n)
                .map(|i| json!({"art": "route", "name": format!("r{i}")}))
                .collect::<Vec<_>>()
                .into()
        };
        assert!(p(liste(PFLEGE_MAX)));
        assert!(!p(liste(PFLEGE_MAX + 1)));
        assert!(p(
            json!([{"art": "route", "name": "r", "zweck": "a".repeat(256)}])
        ));
        for w in [
            json!({}),
            json!([1]),
            json!([{"art": "route", "name": "r"}, {"art": "route", "name": "r"}]),
            json!([{"art": "route"}]),
            json!([{"name": "r"}]),
            json!([{"art": "skill", "name": "r"}]),
            json!([{"art": "route", "name": "R"}]),
            json!([{"art": "mcp", "name": "R"}]),
            json!([{"art": "harness", "name": "vi"}]),
            json!([{"art": "modell", "name": "a b"}]),
            json!([{"art": "route", "name": "r", "zweck": ""}]),
            json!([{"art": "route", "name": "r", "zweck": "a".repeat(257)}]),
            json!([{"art": "route", "name": "r", "verantwortlich": "Team A"}]),
            json!([{"art": "route", "name": "r", "status": "weg"}]),
            json!([{"art": "route", "name": "r", "pruefdatum": "2026-02-30"}]),
            json!([{"art": "route", "name": "r", "zweck": null}]),
            json!([{"art": "route", "name": "r", "klasse": "intern"}]),
            json!([{"art": 1, "name": "r"}]),
        ] {
            assert!(!p(w.clone()), "{w}");
        }
        assert!(gueltig(ENTWURFSMARKIERUNG, &json!(true)));
        assert!(!gueltig(INVENTAR, &json!("an")));
        assert!(gueltig(ENTWURF_SPERRT, &json!(false)));
        assert!(!gueltig(ENTWURF_SPERRT, &json!("aus")));
        assert_eq!(
            eintrag(ENTWURF_SPERRT).expect("key").vorgabe.wert(),
            json!(true)
        );
    }

    #[test]
    fn aufbewahrung_wie_15_1_3() {
        let e = eintrag(PROTOKOLL_AUFBEWAHRUNG).expect("key");
        assert_eq!(e.bereich, Bereich::Admin);
        assert_eq!(e.ebenen, [Platz::Firma]);
        assert_eq!(e.richtung, Richtung::NurFirma);
        assert_eq!(e.vorgabe.wert(), json!(365));
        assert_eq!(AUFBEWAHRUNG_VORGABE, 365);
        for gut in [json!(0), json!(1), json!(365), json!(36_500)] {
            assert!(gueltig(PROTOKOLL_AUFBEWAHRUNG, &gut), "{gut}");
        }
        for schlecht in [
            json!(-1),
            json!(36_501),
            json!(1.5),
            json!("365"),
            json!(true),
        ] {
            assert!(!gueltig(PROTOKOLL_AUFBEWAHRUNG, &schlecht), "{schlecht}");
        }
        // every change at the level `firma` needs a second admin: shorter drops evidence, longer keeps personal data
        for (alt, neu) in [(365, 30), (30, 365), (365, 0), (0, 365)] {
            assert!(
                lockert_firma(e, Some(&json!(alt)), Some(&json!(neu))),
                "{alt} -> {neu}"
            );
        }
        assert!(!lockert_firma(e, None, Some(&json!(365))));
        assert!(!lockert_firma(e, Some(&json!(30)), Some(&json!(30))));
    }

    #[test]
    fn einsicht_wie_15_1_4() {
        for k in [EINSICHT_REGEL, EINSICHT_ZWECKE, EINSICHT_ANTRAG_FRIST] {
            let e = eintrag(k).expect("key");
            assert_eq!(e.bereich, Bereich::Admin, "{k}");
            assert_eq!(e.ebenen, [Platz::Firma], "{k}");
            assert_eq!(e.richtung, Richtung::NurFirma, "{k}");
        }
        assert_eq!(
            eintrag(EINSICHT_REGEL).expect("key").vorgabe.wert(),
            json!("rolle-vier-augen")
        );
        assert_eq!(
            eintrag(EINSICHT_ZWECKE).expect("key").vorgabe.wert(),
            json!(["pruefung", "vorfall", "auskunft"])
        );
        assert_eq!(
            eintrag(EINSICHT_ANTRAG_FRIST).expect("key").vorgabe.wert(),
            json!(600_000)
        );
        for gut in [json!("niemand"), json!("rolle"), json!("rolle-vier-augen")] {
            assert!(gueltig(EINSICHT_REGEL, &gut), "{gut}");
        }
        for schlecht in [
            json!("Rolle"),
            json!(""),
            json!(null),
            json!(["rolle"]),
            json!(true),
        ] {
            assert!(!gueltig(EINSICHT_REGEL, &schlecht), "{schlecht}");
        }
        let viele: Vec<String> = (0..32).map(|i| format!("z{i}")).collect();
        for gut in [
            json!(["pruefung"]),
            json!(["a.b_c-1", "vorfall"]),
            json!(viele),
        ] {
            assert!(gueltig(EINSICHT_ZWECKE, &gut), "{gut}");
        }
        let zu_viele: Vec<String> = (0..33).map(|i| format!("z{i}")).collect();
        for schlecht in [
            json!([]),
            json!(["a", "a"]),
            json!(["Gross"]),
            json!(["frei text"]),
            json!([1]),
            json!("pruefung"),
            json!(zu_viele),
        ] {
            assert!(!gueltig(EINSICHT_ZWECKE, &schlecht), "{schlecht}");
        }
        for gut in [json!(1), json!(600_000), json!(86_400_000)] {
            assert!(gueltig(EINSICHT_ANTRAG_FRIST, &gut), "{gut}");
        }
        for schlecht in [json!(0), json!(86_400_001), json!(1.5), json!("600000")] {
            assert!(!gueltig(EINSICHT_ANTRAG_FRIST, &schlecht), "{schlecht}");
        }
        // the direction (15.12.7): `niemand` < `rolle-vier-augen` < `rolle`; fewer purposes and a shorter deadline narrow
        let regel = eintrag(EINSICHT_REGEL).expect("key");
        for (alt, neu, lockert) in [
            ("rolle-vier-augen", "rolle", true),
            ("niemand", "rolle-vier-augen", true),
            ("niemand", "rolle", true),
            ("rolle", "rolle-vier-augen", false),
            ("rolle-vier-augen", "niemand", false),
            ("rolle", "niemand", false),
        ] {
            assert_eq!(
                lockert_firma(regel, Some(&json!(alt)), Some(&json!(neu))),
                lockert,
                "{alt} -> {neu}"
            );
        }
        assert!(lockert_firma(regel, None, Some(&json!("rolle"))));
        assert!(!lockert_firma(regel, Some(&json!("rolle")), None));
        assert!(lockert_firma(
            regel,
            Some(&json!("x")),
            Some(&json!("niemand"))
        ));
        let zwecke = eintrag(EINSICHT_ZWECKE).expect("key");
        assert!(!lockert_firma(zwecke, None, Some(&json!(["vorfall"]))));
        assert!(lockert_firma(
            zwecke,
            None,
            Some(&json!(["vorfall", "neugier"]))
        ));
        assert!(lockert_firma(zwecke, Some(&json!(["vorfall"])), None));
        let frist = eintrag(EINSICHT_ANTRAG_FRIST).expect("key");
        assert!(!lockert_firma(frist, None, Some(&json!(60_000))));
        assert!(lockert_firma(frist, None, Some(&json!(600_001))));
    }
}
