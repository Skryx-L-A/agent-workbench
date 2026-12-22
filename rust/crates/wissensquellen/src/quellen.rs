//! The source file of a person and its check (rules Q1 to Q7, contract sections 3, 4.1 to 4.4).
//!
//! The file is read with the reader of `uebergang` that refuses a duplicate key. The check runs in the order of section
//! 4.3 and the first reason decides. The result is a [`Quellendatei`] of typed sources.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};
use uebergang::json;
use uebergang::klassen::Klassen;

use crate::form::{
    absolut_form, deckt, hat_zugangsdaten, kennung_form, ort_norm, pfad_form, pfad_gesperrt,
    schluessel_form, url_form, url_teile, zweig_form,
};

/// The most bytes of a source file.
pub const QUELLENDATEI_MAX: usize = 1_048_576;

/// The eight kinds of source (section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art {
    /// A personal Markdown vault in git.
    MarkdownVault,
    /// A company wiki over MCP.
    Wiki,
    /// A ticket system over MCP.
    Tickets,
    /// A project planning over MCP.
    Planung,
    /// A document store in a version control system.
    Dokumentablage,
    /// Git repositories.
    GitRepo,
    /// An existing vector index on a company server.
    Vektorindex,
    /// A public portal over MCP.
    Fachportal,
}

/// How a source is reached (section 4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Zugang {
    /// Git over HTTPS or a local path.
    Git,
    /// A server of the MCP hub.
    Mcp,
    /// A document store in a version control system.
    Versionsverwaltung,
    /// A vector index.
    Index,
}

/// What an area of a source is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bereichsart {
    /// A folder, covered by whole parts.
    Pfad,
    /// An identifier, covered byte for byte.
    Kennung,
    /// The source has no areas.
    Keine,
}

impl Art {
    /// All kinds in the order of the contract table.
    pub const ALLE: [Art; 8] = [
        Art::MarkdownVault,
        Art::Wiki,
        Art::Tickets,
        Art::Planung,
        Art::Dokumentablage,
        Art::GitRepo,
        Art::Vektorindex,
        Art::Fachportal,
    ];

    /// The code in the files.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::MarkdownVault => "markdown-vault",
            Self::Wiki => "wiki",
            Self::Tickets => "tickets",
            Self::Planung => "planung",
            Self::Dokumentablage => "dokumentablage",
            Self::GitRepo => "git-repo",
            Self::Vektorindex => "vektorindex",
            Self::Fachportal => "fachportal",
        }
    }

    /// The kind of a code; `None` for any other text.
    #[must_use]
    pub fn aus_code(code: &str) -> Option<Self> {
        Self::ALLE.into_iter().find(|a| a.code() == code)
    }

    /// The access.
    #[must_use]
    pub fn zugang(self) -> Zugang {
        match self {
            Self::MarkdownVault | Self::GitRepo => Zugang::Git,
            Self::Wiki | Self::Tickets | Self::Planung | Self::Fachportal => Zugang::Mcp,
            Self::Dokumentablage => Zugang::Versionsverwaltung,
            Self::Vektorindex => Zugang::Index,
        }
    }

    /// The kind of area.
    #[must_use]
    pub fn bereichsart(self) -> Bereichsart {
        match self {
            Self::MarkdownVault | Self::GitRepo | Self::Dokumentablage => Bereichsart::Pfad,
            Self::Wiki | Self::Tickets | Self::Planung | Self::Vektorindex => Bereichsart::Kennung,
            Self::Fachportal => Bereichsart::Keine,
        }
    }

    /// Whether writing can be set at all: never for an index and a public portal (rule Q5).
    #[must_use]
    pub fn schreibbar(self) -> bool {
        !matches!(self, Self::Vektorindex | Self::Fachportal)
    }

    /// The fields of a location, as the access names them (section 4.2).
    #[must_use]
    pub fn ort_felder(self) -> &'static [&'static str] {
        match self.zugang() {
            Zugang::Git => &["repo", "zweig"],
            Zugang::Mcp | Zugang::Index => &["server"],
            Zugang::Versionsverwaltung => &["server", "wurzel"],
        }
    }

    /// The mandatory and the optional fields of a place of discovery (section 3).
    #[must_use]
    pub fn fundstelle(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::MarkdownVault | Self::GitRepo => (&["repo", "pfad", "commit"], &["zeilen"]),
            Self::Dokumentablage => (&["pfad", "revision"], &[]),
            Self::Wiki => (&["seite", "revision"], &[]),
            Self::Tickets => (&["ticket"], &["kommentar"]),
            Self::Planung => (&["element"], &[]),
            Self::Vektorindex => (&["sammlung", "punkt", "dokument"], &[]),
            Self::Fachportal => (&["url", "stand"], &[]),
        }
    }
}

impl Zugang {
    /// The access of a code (`git`, `mcp`, `versionsverwaltung`, `index`); `None` for any other text.
    #[must_use]
    pub fn aus_code(code: &str) -> Option<Self> {
        match code {
            "git" => Some(Self::Git),
            "mcp" => Some(Self::Mcp),
            "versionsverwaltung" => Some(Self::Versionsverwaltung),
            "index" => Some(Self::Index),
            _ => None,
        }
    }
}

/// The identity of a location for the comparison of sources and for the limits of the admins (section 4.4): the access and
/// the place; an URL or path is normalised, the key of a server of the hub is not.
#[must_use]
pub fn ort_kennung(zugang: Zugang, ort: &str) -> String {
    match zugang {
        Zugang::Git => format!("git {}", ort_norm(ort)),
        Zugang::Versionsverwaltung => format!("vv {}", ort_norm(ort)),
        Zugang::Index => format!("index {}", ort_norm(ort)),
        Zugang::Mcp => format!("mcp {ort}"),
    }
}

/// The place of a document store as one path: scheme and host, and below it the path of `server` followed by `wurzel`. The two
/// fields can be split at any `/`, so only the whole path names a place. `None` when `server` is not canonical.
#[must_use]
pub fn ablage_ort(server: &str, wurzel: &str) -> Option<(String, String)> {
    let (kopf, pfad) = url_teile(server)?;
    Some((kopf, pfad_verbinden(&pfad, wurzel)))
}

/// Two paths joined with `/`; an empty one adds nothing.
pub(crate) fn pfad_verbinden(oben: &str, unten: &str) -> String {
    [oben, unten]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// An area of a source with its own class and maybe its own customer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bereich {
    /// The class, a key of the settings.
    pub datenklasse: String,
    /// The customer of the area.
    pub kunde: Option<String>,
}

/// One source of the file, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quelle {
    /// The kind.
    pub art: Art,
    /// The location; the fields are those of [`Art::ort_felder`].
    pub ort: BTreeMap<String, String>,
    /// The class of the source.
    pub datenklasse: Option<String>,
    /// The customer of the whole source.
    pub kunde: Option<String>,
    /// Area to class and customer.
    pub bereiche: BTreeMap<String, Bereich>,
    /// The key `bereiche` is in the file, also when it is empty.
    pub bereiche_angegeben: bool,
    /// The selection; `None` reads the whole source.
    pub nur: Option<Vec<String>>,
    /// The absolute path of the rule file (a vault only).
    pub regeldatei: Option<String>,
    /// Writing is set explicitly.
    pub schreiben: bool,
    /// The source is on.
    pub an: bool,
}

impl Quelle {
    /// The identity of the location of the source (see [`ort_kennung`]).
    #[must_use]
    pub fn ort_kennung(&self) -> String {
        let feld = match self.art.zugang() {
            Zugang::Git => "repo",
            Zugang::Mcp | Zugang::Index | Zugang::Versionsverwaltung => "server",
        };
        ort_kennung(self.art.zugang(), self.ort_feld(feld))
    }

    /// The field of the location.
    #[must_use]
    pub fn ort_feld(&self, name: &str) -> &str {
        self.ort.get(name).map_or("", String::as_str)
    }
}

/// A checked source file: the sources by their key, in the byte order of the keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quellendatei {
    /// The sources.
    pub quellen: BTreeMap<String, Quelle>,
}

/// Why a source file is invalid; checked in this order (section 4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// An unknown or missing key, a wrong type, a key outside the key form, an area without a class, an empty or doubled selection.
    Form,
    /// `fassung` is not 1.
    Fassung,
    /// The kind is none of the eight.
    ArtUnbekannt,
    /// A name or password before `@` in a URL.
    ZugangsdatenImOrt,
    /// The fields of the location do not fit the access, a value has the wrong form, or the rule file is no absolute path.
    OrtForm,
    /// A data class is not in `klassen` of the settings.
    DatenklasseUnbekannt,
    /// A customer is not in `kunden` of the settings.
    KundeUnbekannt,
    /// A portal with `bereiche` or `nur`.
    BereicheNichtMoeglich,
    /// A path or an identifier of an area has the wrong form or lies in a locked folder.
    BereichForm,
    /// `regeldatei` at a kind other than a vault.
    RegeldateiNurVault,
    /// `regeldatei` together with `datenklasse` or `bereiche`.
    RegeldateiAusschliesslich,
    /// The source has a customer and an area names another.
    KundeWiderspruch,
    /// `schreiben: true` at an index or a portal.
    SchreibenNichtMoeglich,
    /// Two sources of the same location with the same coverage.
    Doppelt,
    /// Two sources of the same location with coverages that overlap.
    Ueberlappend,
    /// The file lies at another place than the state of the person (section 4.6).
    OrtFremd,
    /// The file was changed by another person (section 4.6).
    FremdeAenderung,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Fassung => "fassung",
            Self::ArtUnbekannt => "art-unbekannt",
            Self::ZugangsdatenImOrt => "zugangsdaten-im-ort",
            Self::OrtForm => "ort-form",
            Self::DatenklasseUnbekannt => "datenklasse-unbekannt",
            Self::KundeUnbekannt => "kunde-unbekannt",
            Self::BereicheNichtMoeglich => "bereiche-nicht-moeglich",
            Self::BereichForm => "bereich-form",
            Self::RegeldateiNurVault => "regeldatei-nur-vault",
            Self::RegeldateiAusschliesslich => "regeldatei-ausschliesslich",
            Self::KundeWiderspruch => "kunde-widerspruch",
            Self::SchreibenNichtMoeglich => "schreiben-nicht-moeglich",
            Self::Doppelt => "doppelt",
            Self::Ueberlappend => "ueberlappend",
            Self::OrtFremd => "ort-fremd",
            Self::FremdeAenderung => "fremde-aenderung",
        }
    }
}

/// How the reading of a source file ends without a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fehler {
    /// Exit 3: no JSON, no object or a duplicate key; the input is too large.
    Unlesbar,
    /// Exit 5: the content is invalid; the first reason and the affected keys, sorted.
    Ungueltig {
        /// The first reason.
        grund: Grund,
        /// The affected sources.
        quellen: Vec<String>,
    },
}

impl Fehler {
    /// The exit code of the error.
    #[must_use]
    pub fn exit(&self) -> u8 {
        match self {
            Self::Unlesbar => 3,
            Self::Ungueltig { .. } => 5,
        }
    }
}

fn ungueltig(grund: Grund, quellen: &[&str]) -> Fehler {
    let menge: BTreeSet<String> = quellen.iter().map(|s| (*s).to_owned()).collect();
    Fehler::Ungueltig {
        grund,
        quellen: menge.into_iter().collect(),
    }
}

/// Checks one condition over all sources; if it holds for some, the finding names all of them, sorted (section 4.3).
fn betroffene(
    quellen: &BTreeMap<String, Quelle>,
    grund: Grund,
    trifft: impl Fn(&Quelle) -> bool,
) -> Result<(), Fehler> {
    let namen: Vec<&str> = quellen
        .iter()
        .filter(|(_, q)| trifft(q))
        .map(|(s, _)| s.as_str())
        .collect();
    if namen.is_empty() {
        Ok(())
    } else {
        Err(ungueltig(grund, &namen))
    }
}

/// A source as read from the file: the kind is still a text.
struct Roh {
    art: String,
    quelle: Quelle,
}

const FELDER: [&str; 9] = [
    "art",
    "ort",
    "datenklasse",
    "kunde",
    "bereiche",
    "nur",
    "regeldatei",
    "schreiben",
    "an",
];

/// A field that is absent or of the type `f` returns; `Err` for a wrong type.
fn feld<'a, T>(
    objekt: &'a Map<String, Value>,
    name: &str,
    f: impl Fn(&'a Value) -> Option<T>,
) -> Result<Option<T>, ()> {
    objekt
        .get(name)
        .map_or(Ok(None), |w| f(w).map(Some).ok_or(()))
}

fn text(w: &Value) -> Option<String> {
    w.as_str().map(str::to_owned)
}

fn bereich_lesen(w: &Value) -> Option<Bereich> {
    let Value::Object(o) = w else {
        return None;
    };
    if !o
        .keys()
        .all(|k| matches!(k.as_str(), "datenklasse" | "kunde"))
    {
        return None;
    }
    Some(Bereich {
        datenklasse: text(o.get("datenklasse")?)?,
        kunde: feld(o, "kunde", text).ok()?,
    })
}

fn auswahl_lesen(w: &Value) -> Option<Vec<String>> {
    let Value::Array(liste) = w else {
        return None;
    };
    let nur: Vec<String> = liste.iter().map(text).collect::<Option<_>>()?;
    let menge: BTreeSet<&String> = nur.iter().collect();
    (!nur.is_empty() && menge.len() == nur.len()).then_some(nur)
}

/// One source in its form (reason `form`).
fn quelle_lesen(w: &Value) -> Option<Roh> {
    let Value::Object(o) = w else {
        return None;
    };
    if !o.keys().all(|k| FELDER.contains(&k.as_str()))
        || !o.contains_key("art")
        || !o.contains_key("ort")
    {
        return None;
    }
    let ort = match o.get("ort")? {
        Value::Object(m) => m
            .iter()
            .map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
            .collect::<Option<BTreeMap<_, _>>>()?,
        _ => return None,
    };
    let bereiche = feld(o, "bereiche", |w| {
        let Value::Object(m) = w else {
            return None;
        };
        m.iter()
            .map(|(k, v)| bereich_lesen(v).map(|b| (k.clone(), b)))
            .collect::<Option<BTreeMap<_, _>>>()
    })
    .ok()?;
    Some(Roh {
        art: text(o.get("art")?)?,
        quelle: Quelle {
            art: Art::MarkdownVault,
            ort,
            datenklasse: feld(o, "datenklasse", text).ok()?,
            kunde: feld(o, "kunde", text).ok()?,
            bereiche_angegeben: bereiche.is_some(),
            bereiche: bereiche.unwrap_or_default(),
            nur: feld(o, "nur", auswahl_lesen).ok()?,
            regeldatei: feld(o, "regeldatei", text).ok()?,
            schreiben: feld(o, "schreiben", Value::as_bool).ok()?.unwrap_or(false),
            an: feld(o, "an", Value::as_bool).ok()?.unwrap_or(true),
        },
    })
}

/// The form of a location after its access (reason `ort-form`).
fn ort_gut(q: &Quelle) -> bool {
    let ort = &q.ort;
    let felder: BTreeSet<&str> = ort.keys().map(String::as_str).collect();
    let soll: BTreeSet<&str> = q.art.ort_felder().iter().copied().collect();
    if felder != soll {
        return false;
    }
    let gut = match q.art.zugang() {
        Zugang::Git => {
            (url_form(q.ort_feld("repo")) || absolut_form(q.ort_feld("repo")))
                && zweig_form(q.ort_feld("zweig"))
        }
        Zugang::Mcp => schluessel_form(q.ort_feld("server")),
        Zugang::Versionsverwaltung => {
            url_form(q.ort_feld("server"))
                && (q.ort_feld("wurzel").is_empty() || pfad_form(q.ort_feld("wurzel")))
        }
        Zugang::Index => url_form(q.ort_feld("server")),
    };
    gut && q.regeldatei.as_deref().is_none_or(absolut_form)
}

/// What a source covers: paths below the root of the location, or identifiers (`None` is everything).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Abdeckung {
    Pfade(Vec<String>),
    Kennungen(Option<Vec<String>>),
}

/// The identity for the comparison of two sources and the coverage of a source (section 4.4). Areas of identifiers are compared
/// only between sources of the same kind, so the kind is part of the identity there; paths are compared across kinds.
pub(crate) fn abdeckung(q: &Quelle) -> (String, Abdeckung) {
    let ablage = if q.art == Art::Dokumentablage {
        ablage_ort(q.ort_feld("server"), q.ort_feld("wurzel"))
    } else {
        None
    };
    let (kennung, wurzel) = match ablage {
        Some((kopf, pfad)) => (format!("vv {kopf}"), pfad),
        None if q.art.bereichsart() == Bereichsart::Pfad => (q.ort_kennung(), String::new()),
        None => (
            format!("{} {}", q.ort_kennung(), q.art.code()),
            String::new(),
        ),
    };
    let abdeckung = if q.art.bereichsart() == Bereichsart::Pfad {
        let mut spannen: Vec<String> = q
            .nur
            .clone()
            .unwrap_or_else(|| vec![String::new()])
            .iter()
            .map(|n| pfad_verbinden(&wurzel, n))
            .collect();
        spannen.sort();
        Abdeckung::Pfade(spannen)
    } else {
        Abdeckung::Kennungen(q.nur.clone().map(|mut n| {
            n.sort();
            n
        }))
    };
    (kennung, abdeckung)
}

pub(crate) fn ueberlappt(a: &Abdeckung, b: &Abdeckung) -> bool {
    match (a, b) {
        (Abdeckung::Pfade(x), Abdeckung::Pfade(y)) => x
            .iter()
            .any(|p| y.iter().any(|q| deckt(p, q) || deckt(q, p))),
        (Abdeckung::Kennungen(Some(x)), Abdeckung::Kennungen(Some(y))) => {
            x.iter().any(|k| y.contains(k))
        }
        _ => true,
    }
}

/// Checks the typed sources after the form (conditions 2 to 14 of section 4.3).
fn pruefen(
    fassung_eins: bool,
    roh: BTreeMap<String, Roh>,
    klassen: &Klassen,
) -> Result<Quellendatei, Fehler> {
    if !fassung_eins {
        return Err(Fehler::Ungueltig {
            grund: Grund::Fassung,
            quellen: Vec::new(),
        });
    }
    let unbekannt: Vec<&str> = roh
        .iter()
        .filter(|(_, r)| Art::aus_code(&r.art).is_none())
        .map(|(s, _)| s.as_str())
        .collect();
    if !unbekannt.is_empty() {
        return Err(ungueltig(Grund::ArtUnbekannt, &unbekannt));
    }
    let quellen: BTreeMap<String, Quelle> = roh
        .into_iter()
        .filter_map(|(s, r)| Art::aus_code(&r.art).map(|art| (s, Quelle { art, ..r.quelle })))
        .collect();
    betroffene(&quellen, Grund::ZugangsdatenImOrt, |q| {
        q.ort.values().any(|v| hat_zugangsdaten(v))
    })?;
    betroffene(&quellen, Grund::OrtForm, |q| !ort_gut(q))?;
    betroffene(&quellen, Grund::DatenklasseUnbekannt, |q| {
        let mut alle = q
            .datenklasse
            .iter()
            .chain(q.bereiche.values().map(|b| &b.datenklasse));
        alle.any(|k| klassen.rang(k).is_none())
    })?;
    betroffene(&quellen, Grund::KundeUnbekannt, |q| {
        let mut alle = q
            .kunde
            .iter()
            .chain(q.bereiche.values().filter_map(|b| b.kunde.as_ref()));
        alle.any(|k| !klassen.kunden.contains(k))
    })?;
    betroffene(&quellen, Grund::BereicheNichtMoeglich, |q| {
        q.art.bereichsart() == Bereichsart::Keine && (q.bereiche_angegeben || q.nur.is_some())
    })?;
    betroffene(&quellen, Grund::BereichForm, |q| {
        let mut alle = q.bereiche.keys().chain(q.nur.iter().flatten());
        match q.art.bereichsart() {
            Bereichsart::Pfad => alle.any(|b| !pfad_form(b) || pfad_gesperrt(b)),
            Bereichsart::Kennung => alle.any(|b| !kennung_form(b)),
            Bereichsart::Keine => false,
        }
    })?;
    betroffene(&quellen, Grund::RegeldateiNurVault, |q| {
        q.regeldatei.is_some() && q.art != Art::MarkdownVault
    })?;
    betroffene(&quellen, Grund::RegeldateiAusschliesslich, |q| {
        q.regeldatei.is_some() && (q.datenklasse.is_some() || q.bereiche_angegeben)
    })?;
    betroffene(&quellen, Grund::KundeWiderspruch, |q| {
        q.kunde.as_ref().is_some_and(|kunde| {
            q.bereiche
                .values()
                .any(|b| b.kunde.as_ref().is_some_and(|k| k != kunde))
        })
    })?;
    betroffene(&quellen, Grund::SchreibenNichtMoeglich, |q| {
        q.schreiben && !q.art.schreibbar()
    })?;
    let namen: Vec<&String> = quellen.keys().collect();
    let abd: Vec<(String, Abdeckung)> = quellen.values().map(abdeckung).collect();
    let mut paare: Vec<(&str, &str, Grund)> = Vec::new();
    for (i, a) in namen.iter().enumerate() {
        for (j, b) in namen.iter().enumerate().skip(i + 1) {
            if abd[i].0 == abd[j].0 && ueberlappt(&abd[i].1, &abd[j].1) {
                let grund = if abd[i].1 == abd[j].1 {
                    Grund::Doppelt
                } else {
                    Grund::Ueberlappend
                };
                paare.push((a.as_str(), b.as_str(), grund));
            }
        }
    }
    if let Some(&(_, _, grund)) = paare.first() {
        // The reason of the first pair; all sources of a pair with this reason are named.
        let genannt: Vec<&str> = paare
            .iter()
            .filter(|p| p.2 == grund)
            .flat_map(|p| [p.0, p.1])
            .collect();
        return Err(ungueltig(grund, &genannt));
    }
    Ok(Quellendatei { quellen })
}

impl Quellendatei {
    /// Reads and checks a source file from its bytes.
    ///
    /// # Errors
    ///
    /// [`Fehler::Unlesbar`] for bytes that are no JSON object, a duplicate key or more than [`QUELLENDATEI_MAX`] bytes,
    /// [`Fehler::Ungueltig`] with the first reason of section 4.3.
    pub fn lesen(bytes: &[u8], klassen: &Klassen) -> Result<Self, Fehler> {
        if bytes.len() > QUELLENDATEI_MAX {
            return Err(Fehler::Unlesbar);
        }
        let Value::Object(oben) = json::lesen(bytes).map_err(|_| Fehler::Unlesbar)? else {
            return Err(Fehler::Unlesbar);
        };
        Self::aus_wert(&oben, klassen)
    }

    /// Reads and checks a source file and then the state of the file (section 4.6): where it lies and who changed it. Without a
    /// state nothing more is checked.
    ///
    /// # Errors
    ///
    /// Those of [`Quellendatei::lesen`]; then `form` for a state of a wrong form, `ort-fremd` and `fremde-aenderung`.
    pub fn lesen_mit_zustand(
        bytes: &[u8],
        klassen: &Klassen,
        zustand: Option<&Value>,
    ) -> Result<Self, Fehler> {
        let quellen = Self::lesen(bytes, klassen)?;
        if let Some(z) = zustand {
            Zustand::aus_json(z)?.pruefen()?;
        }
        Ok(quellen)
    }

    /// Checks a source file that is already a JSON object.
    ///
    /// # Errors
    ///
    /// [`Fehler::Ungueltig`] with the first reason of section 4.3.
    pub fn aus_wert(oben: &Map<String, Value>, klassen: &Klassen) -> Result<Self, Fehler> {
        let form = || Fehler::Ungueltig {
            grund: Grund::Form,
            quellen: Vec::new(),
        };
        if oben.len() != 2 || !oben.contains_key("fassung") {
            return Err(form());
        }
        let Some(Value::Object(roh_quellen)) = oben.get("quellen") else {
            return Err(form());
        };
        let Some(fassung) = oben.get("fassung").filter(|w| w.is_i64() || w.is_u64()) else {
            return Err(form());
        };
        let mut roh = BTreeMap::new();
        let mut schlecht: Vec<&str> = Vec::new();
        for (s, w) in roh_quellen {
            match quelle_lesen(w) {
                Some(r) if schluessel_form(s) => {
                    roh.insert(s.clone(), r);
                }
                _ => schlecht.push(s),
            }
        }
        if !schlecht.is_empty() {
            return Err(ungueltig(Grund::Form, &schlecht));
        }
        pruefen(fassung.as_i64() == Some(1), roh, klassen)
    }
}

/// The state of the source file (section 4.6): where it lies, whose it is and who changed it last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zustand {
    /// The place of the file.
    pub ort: Option<String>,
    /// The place in the state of the person.
    pub ort_soll: Option<String>,
    /// The pseudonym of the person.
    pub person: String,
    /// The pseudonym of the one who changed the file last.
    pub geaendert_von: Option<String>,
}

impl Zustand {
    /// The state of a JSON value.
    ///
    /// # Errors
    ///
    /// [`Fehler::Ungueltig`] with the reason `form`: no object with exactly the four fields, `person` is no text, or another
    /// field is neither a text nor `null`.
    pub fn aus_json(wert: &Value) -> Result<Self, Fehler> {
        let form = || Fehler::Ungueltig {
            grund: Grund::Form,
            quellen: Vec::new(),
        };
        let Value::Object(o) = wert else {
            return Err(form());
        };
        let felder = ["ort", "ort_soll", "person", "geaendert_von"];
        if o.len() != felder.len() || !felder.iter().all(|f| o.contains_key(*f)) {
            return Err(form());
        }
        let opt = |name: &str| match o.get(name) {
            Some(Value::Null) => Ok(None),
            Some(Value::String(t)) => Ok(Some(t.clone())),
            _ => Err(form()),
        };
        Ok(Self {
            ort: opt("ort")?,
            ort_soll: opt("ort_soll")?,
            person: text(o.get("person").unwrap_or(&Value::Null)).ok_or_else(form)?,
            geaendert_von: opt("geaendert_von")?,
        })
    }

    /// Checks place and changer; a value that is not stated cannot be checked and gives no reason.
    ///
    /// # Errors
    ///
    /// [`Fehler::Ungueltig`] with `ort-fremd` or `fremde-aenderung`.
    pub fn pruefen(&self) -> Result<(), Fehler> {
        let fehler = |grund| Fehler::Ungueltig {
            grund,
            quellen: Vec::new(),
        };
        if let (Some(ort), Some(soll)) = (&self.ort, &self.ort_soll)
            && ort != soll
        {
            return Err(fehler(Grund::OrtFremd));
        }
        if self
            .geaendert_von
            .as_ref()
            .is_some_and(|g| *g != self.person)
        {
            return Err(fehler(Grund::FremdeAenderung));
        }
        Ok(())
    }
}
