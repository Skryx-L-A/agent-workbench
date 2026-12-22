//! Grading one piece of a source: data class, customer and where the data class comes from (rules Q3, Q4, Q7, Q8, Q14,
//! section 6.1).
//!
//! The unit `{datenklasse, kunde}` that this module returns goes unchanged to the decision `darf` of `datentor`
//! ([`Einstufung::darf`]); there is no second class path. The default class is set here, never in the gate. One function,
//! [`grundklasse`], takes the data class of a piece from the rule file, an area or the source; the head of a note and the
//! lower limit of the admins per kind and location lift it afterwards, in [`einstufen`]. The quality of a document is not an
//! input here: it never changes the data class (section 7.5).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use datentor::Vorgabe;
use notiz_kern::text::{exclusion_key, strip};
use serde_json::Value;
use uebergang::klassen::Klassen;
use uebergang::rechnung::{Regeldatei, naechster};

use crate::form::{deckt, kennung_form, ordner_von, pfad_form, pfad_gesperrt};
use crate::quellen::{Art, Bereichsart, Quelle, Quellendatei};
use crate::untergrenze::{self, Untergrenzen};

/// The most bytes of a rule file.
pub const REGELDATEI_MAX: usize = 1_048_576;

/// What is known of the rule file of a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegelStand {
    /// There is no file (or it is no regular file): the source delivers nothing.
    Fehlt,
    /// The file has a wrong form: the source delivers nothing.
    Ungueltig,
    /// The checked rule file of `uebergang`.
    Gelesen(Box<Regeldatei>),
}

/// The rule files by the key of the source.
pub type Regeldateien = BTreeMap<String, RegelStand>;

/// Opens a file for reading, never through a link in the last part of the path. A named pipe does not block.
#[cfg(unix)]
fn ohne_link_oeffnen(pfad: &Path) -> Option<File> {
    use rustix::fs::{Mode, OFlags};
    let flags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);
    rustix::fs::open(pfad, flags, Mode::empty())
        .ok()
        .map(File::from)
}

/// Opens a file for reading when the path names a regular file and no link. The check and the opening are two steps here.
#[cfg(not(unix))]
fn ohne_link_oeffnen(pfad: &Path) -> Option<File> {
    std::fs::symlink_metadata(pfad)
        .is_ok_and(|m| m.is_file())
        .then(|| File::open(pfad).ok())
        .flatten()
}

impl RegelStand {
    /// The state of the bytes of a file; `None` is a missing file.
    #[must_use]
    pub fn aus_bytes(bytes: Option<&[u8]>, klassen: &Klassen) -> Self {
        match bytes {
            None => Self::Fehlt,
            Some(b) if b.len() > REGELDATEI_MAX => Self::Ungueltig,
            Some(b) => Regeldatei::lesen(b, klassen)
                .map_or(Self::Ungueltig, |r| Self::Gelesen(Box::new(r))),
        }
    }

    /// Reads the file at an absolute path: only a regular file, never through a link, at most [`REGELDATEI_MAX`] bytes. The kind
    /// of the file is asked at the open file, so a change of the path between two steps has no effect.
    #[must_use]
    pub fn aus_datei(pfad: &Path, klassen: &Klassen) -> Self {
        let Some(datei) = ohne_link_oeffnen(pfad) else {
            return Self::Fehlt;
        };
        if !datei.metadata().is_ok_and(|m| m.is_file()) {
            return Self::Fehlt;
        }
        let mut bytes = Vec::new();
        let grenze = u64::try_from(REGELDATEI_MAX)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        if datei.take(grenze).read_to_end(&mut bytes).is_err() {
            return Self::Fehlt;
        }
        Self::aus_bytes(Some(&bytes), klassen)
    }
}

/// The head of a note as far as the grading reads it: two fields, each a text or something else (`None`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KopfFelder {
    /// `datenklasse`: absent, a text, or a value that is no text.
    pub datenklasse: Option<Option<String>>,
    /// `kunde`: absent, a text, or a value that is no text.
    pub kunde: Option<Option<String>>,
}

/// The head of a request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum KopfFeld {
    /// No head is named.
    #[default]
    Fehlt,
    /// The head is named without a value: the note has none.
    Null,
    /// The head is unreadable; the piece gets the highest class.
    Unlesbar,
    /// The two fields.
    Felder(KopfFelder),
    /// Any other form: the request is wrong.
    Falsch,
}

impl KopfFeld {
    /// The head of a JSON value: absent, `null`, the text `unlesbar`, an object, or any other value (wrong).
    #[must_use]
    pub fn aus_json(wert: Option<&Value>) -> Self {
        match wert {
            None => Self::Fehlt,
            Some(Value::Null) => Self::Null,
            Some(Value::String(t)) if t == "unlesbar" => Self::Unlesbar,
            Some(Value::Object(k)) => Self::Felder(KopfFelder {
                datenklasse: k.get("datenklasse").map(|w| w.as_str().map(str::to_owned)),
                kunde: k.get("kunde").map(|w| w.as_str().map(str::to_owned)),
            }),
            Some(_) => Self::Falsch,
        }
    }
}

/// A field of a request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Feld {
    #[default]
    Fehlt,
    Null,
    Text(String),
    Falsch,
}

/// A request for the grading of one piece (section 6.1, point 2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anfrage {
    kaputt: bool,
    pfad: Feld,
    bereich: Feld,
    kopf: KopfFeld,
}

impl Anfrage {
    /// A request for a piece of a kind with paths.
    #[must_use]
    pub fn pfad(pfad: &str) -> Self {
        Self {
            pfad: Feld::Text(pfad.to_owned()),
            ..Self::default()
        }
    }

    /// A request for a piece of a kind with identifiers; `None` is a piece without an area.
    #[must_use]
    pub fn bereich(bereich: Option<&str>) -> Self {
        Self {
            bereich: bereich.map_or(Feld::Null, |b| Feld::Text(b.to_owned())),
            ..Self::default()
        }
    }

    /// The request for the portal: it names nothing.
    #[must_use]
    pub fn leer() -> Self {
        Self::default()
    }

    /// Adds the head of the note (a vault only).
    #[must_use]
    pub fn mit_kopf(mut self, kopf: KopfFeld) -> Self {
        self.kopf = kopf;
        self
    }

    /// The request of a JSON value; a wrong form is kept and gives `anfrage-form` when the request is graded.
    #[must_use]
    pub fn aus_json(wert: &Value) -> Self {
        let Value::Object(o) = wert else {
            return Self {
                kaputt: true,
                ..Self::default()
            };
        };
        let feld = |name: &str| match o.get(name) {
            None => Feld::Fehlt,
            Some(Value::Null) => Feld::Null,
            Some(Value::String(t)) => Feld::Text(t.clone()),
            Some(_) => Feld::Falsch,
        };
        let kopf = KopfFeld::aus_json(o.get("kopf"));
        Self {
            kaputt: !o
                .keys()
                .all(|k| matches!(k.as_str(), "pfad" | "bereich" | "kopf")),
            pfad: feld("pfad"),
            bereich: feld("bereich"),
            kopf,
        }
    }
}

/// The unit that goes to `darf`: data class and customer. No customer is `None`, several customers are the empty text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einheit {
    /// The data class, a key of the settings.
    pub datenklasse: String,
    /// The customer.
    pub kunde: Option<String>,
}

/// Where the data class of a piece comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datenherkunft {
    /// An entry of the rule file, or its default class.
    Regeldatei,
    /// An area of the source.
    Bereich,
    /// The data class of the source.
    Quelle,
    /// The default class of the settings.
    Vorgabestufe,
    /// The head of the note, which lifts the data class.
    Kopf,
    /// The lower limit of the admins per kind or location, which lifts the data class.
    Untergrenze,
}

impl Datenherkunft {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Regeldatei => "regeldatei",
            Self::Bereich => "bereich",
            Self::Quelle => "quelle",
            Self::Vorgabestufe => "vorgabestufe",
            Self::Kopf => "kopf",
            Self::Untergrenze => "untergrenze",
        }
    }
}

/// A finding on the head of a note; the variants stand in the order of their codes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Befund {
    /// The class of the head lies below the class of the folder and does not count.
    KopfNiedriger,
    /// The class of the head is unknown and counts as the highest class.
    KopfUnbekannt,
    /// The head is unreadable and counts as the highest class.
    KopfUnlesbar,
}

impl Befund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::KopfNiedriger => "kopf-niedriger",
            Self::KopfUnbekannt => "kopf-unbekannt",
            Self::KopfUnlesbar => "kopf-unlesbar",
        }
    }
}

/// Why a piece delivers nothing; checked in the order of section 6.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// The source is not in the file.
    QuelleUnbekannt,
    /// The source is off.
    QuelleAus,
    /// The request does not fit the kind of the source.
    AnfrageForm,
    /// The path lies in a locked folder.
    PfadGesperrt,
    /// The piece lies outside the selection.
    AusserhalbAuswahl,
    /// The rule file of the source is missing.
    RegeldateiFehlt,
    /// The rule file of the source has a wrong form.
    RegeldateiUngueltig,
    /// The limits of the admins have a wrong form.
    UntergrenzeForm,
    /// A limit names a data class that the settings do not know.
    UntergrenzeDatenklasseUnbekannt,
}

impl Grund {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::QuelleUnbekannt => "quelle-unbekannt",
            Self::QuelleAus => "quelle-aus",
            Self::AnfrageForm => "anfrage-form",
            Self::PfadGesperrt => "pfad-gesperrt",
            Self::AusserhalbAuswahl => "ausserhalb-auswahl",
            Self::RegeldateiFehlt => "regeldatei-fehlt",
            Self::RegeldateiUngueltig => "regeldatei-ungueltig",
            Self::UntergrenzeForm => "untergrenze-form",
            Self::UntergrenzeDatenklasseUnbekannt => "untergrenze-datenklasse-unbekannt",
        }
    }
}

/// The grading of one piece.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einstufung {
    /// The unit for `darf`.
    pub einheit: Einheit,
    /// Where the data class comes from.
    pub herkunft: Datenherkunft,
    /// The area: the entry of the rule file, the area of the source, or the area of the request.
    pub bereich: Option<String>,
    /// The findings on the head, sorted.
    pub befunde: Vec<Befund>,
    /// The source writes explicitly (the setting `schreiben`).
    pub schreiben: bool,
}

impl Einstufung {
    /// The decision of the gate for this unit on the route of the session.
    #[must_use]
    pub fn darf(&self, vorgabe: &Vorgabe, route: Option<&str>) -> datentor::Antwort {
        let einheit = datentor::Einheit {
            klasse: Some(self.einheit.datenklasse.as_str()),
        };
        datentor::darf(vorgabe, &einheit, route, self.einheit.kunde.as_deref())
    }
}

/// The data class of a piece before the head, the customers it brings, the origin and the area.
struct Grundklasse {
    klasse: String,
    herkunft: Datenherkunft,
    bereich: Option<String>,
    kunden: BTreeSet<String>,
}

/// Data class and customers of a piece of a kind with paths or identifiers, from the rule file, the areas and the source.
/// Customers go first: the union of the customers of the source, the area and the entry; the limits of the admins raise the
/// class later and never touch a customer.
fn grundklasse(
    klassen: &Klassen,
    q: &Quelle,
    regeldatei: Option<&Regeldatei>,
    ordner: Option<&str>,
    kennung: Option<&str>,
) -> Grundklasse {
    let mut kunden: BTreeSet<String> = q.kunde.iter().cloned().collect();
    if let (Some(rd), Some(ordner)) = (regeldatei, ordner) {
        return match naechster(&rd.ordner, ordner).and_then(|n| rd.ordner.get_key_value(n)) {
            Some((n, r)) => {
                kunden.extend(r.kunden.iter().cloned());
                Grundklasse {
                    klasse: r.klasse.clone(),
                    herkunft: Datenherkunft::Regeldatei,
                    bereich: Some(n.clone()),
                    kunden,
                }
            }
            None => Grundklasse {
                klasse: rd.vorgabe.clone(),
                herkunft: Datenherkunft::Regeldatei,
                bereich: None,
                kunden,
            },
        };
    }
    let bereich = match (ordner, kennung) {
        (Some(o), _) => naechster(&q.bereiche, o).map(str::to_owned),
        (None, Some(k)) => q.bereiche.contains_key(k).then(|| k.to_owned()),
        (None, None) => None,
    };
    if let Some(b) = bereich.as_ref().and_then(|b| q.bereiche.get(b)) {
        kunden.extend(b.kunde.iter().cloned());
        return Grundklasse {
            klasse: b.datenklasse.clone(),
            herkunft: Datenherkunft::Bereich,
            bereich,
            kunden,
        };
    }
    match &q.datenklasse {
        Some(k) => Grundklasse {
            klasse: k.clone(),
            herkunft: Datenherkunft::Quelle,
            bereich: None,
            kunden,
        },
        None => Grundklasse {
            klasse: klassen.stufe.clone(),
            herkunft: Datenherkunft::Vorgabestufe,
            bereich: None,
            kunden,
        },
    }
}

/// The head lifts the data class and adds customers (rules U3 and U4 of `uebergang`); it never lowers.
fn kopf_anwenden(
    klassen: &Klassen,
    rd: Option<&Regeldatei>,
    kopf: &KopfFeld,
    g: &mut Grundklasse,
    befunde: &mut Vec<Befund>,
) -> Result<(), Grund> {
    let felder = match kopf {
        KopfFeld::Fehlt | KopfFeld::Null => return Ok(()),
        KopfFeld::Falsch => return Err(Grund::AnfrageForm),
        KopfFeld::Unlesbar => {
            befunde.push(Befund::KopfUnlesbar);
            klassen.hoechste().clone_into(&mut g.klasse);
            g.herkunft = Datenherkunft::Kopf;
            // The head may name another customer than the source: with one known customer the piece counts as one of several.
            if !g.kunden.is_empty() {
                g.kunden.insert(String::new());
            }
            return Ok(());
        }
        KopfFeld::Felder(f) => f,
    };
    if let Some(wert) = &felder.datenklasse {
        let alt: BTreeMap<String, &String> = rd
            .iter()
            .flat_map(|r| r.altklassen.iter())
            .map(|(k, v)| (exclusion_key(k), v))
            .collect();
        let k = match wert.as_deref().map(strip) {
            Some(t) if alt.contains_key(&exclusion_key(t)) => alt[&exclusion_key(t)].clone(),
            Some(t) if klassen.rang(t).is_some() => t.to_owned(),
            _ => {
                befunde.push(Befund::KopfUnbekannt);
                klassen.hoechste().to_owned()
            }
        };
        match klassen.rang_streng(&k).cmp(&klassen.rang_streng(&g.klasse)) {
            std::cmp::Ordering::Greater => {
                g.klasse = k;
                g.herkunft = Datenherkunft::Kopf;
            }
            std::cmp::Ordering::Less => befunde.push(Befund::KopfNiedriger),
            std::cmp::Ordering::Equal => {}
        }
    }
    if let Some(wert) = &felder.kunde {
        match wert {
            None => {
                g.kunden.insert(String::new());
            }
            Some(text) => {
                let teile: Vec<&str> = text.split(',').map(strip).collect();
                if teile != ["-"] {
                    for t in teile.into_iter().filter(|t| !t.is_empty()) {
                        let neu = rd
                            .and_then(|r| r.altkunden.get(t))
                            .map_or(t, String::as_str);
                        g.kunden.insert(neu.to_owned());
                    }
                }
            }
        }
    }
    Ok(())
}

/// No customer is `None`, one customer is that one, several customers are the empty text (which blocks `darf` on every route).
fn kunde_aus(kunden: BTreeSet<String>) -> Option<String> {
    let mut iter = kunden.into_iter();
    let erster = iter.next()?;
    Some(if iter.next().is_none() {
        erster
    } else {
        String::new()
    })
}

/// The request of a piece of a kind with paths: the path, or `None` for a wrong form.
fn pfad_anfrage(a: &Anfrage) -> Option<&str> {
    match (&a.pfad, &a.bereich) {
        (Feld::Text(p), Feld::Fehlt) if pfad_form(p) => Some(p),
        _ => None,
    }
}

/// Grades one piece of a source.
///
/// # Errors
///
/// The first [`Grund`] of section 6.1 that applies (a refused set of limits first of all); then the piece delivers nothing.
pub fn einstufen(
    klassen: &Klassen,
    quellen: &Quellendatei,
    regeln: &Regeldateien,
    quelle: &str,
    anfrage: &Anfrage,
    untergrenzen: &Untergrenzen,
) -> Result<Einstufung, Grund> {
    untergrenzen.pruefen().map_err(|g| match g {
        untergrenze::Grund::Form => Grund::UntergrenzeForm,
        untergrenze::Grund::DatenklasseUnbekannt => Grund::UntergrenzeDatenklasseUnbekannt,
    })?;
    let q = quellen.quellen.get(quelle).ok_or(Grund::QuelleUnbekannt)?;
    if !q.an {
        return Err(Grund::QuelleAus);
    }
    if anfrage.kaputt || (anfrage.kopf != KopfFeld::Fehlt && q.art != Art::MarkdownVault) {
        return Err(Grund::AnfrageForm);
    }
    let mut befunde = Vec::new();
    let mut g;
    let mut regel = None;
    let mut stueck = None;
    match q.art.bereichsart() {
        Bereichsart::Pfad => {
            let pfad = pfad_anfrage(anfrage).ok_or(Grund::AnfrageForm)?;
            stueck = Some(pfad);
            if pfad_gesperrt(pfad) {
                return Err(Grund::PfadGesperrt);
            }
            if q.nur
                .as_ref()
                .is_some_and(|nur| !nur.iter().any(|n| deckt(n, pfad)))
            {
                return Err(Grund::AusserhalbAuswahl);
            }
            if q.regeldatei.is_some() {
                match regeln.get(quelle) {
                    None | Some(RegelStand::Fehlt) => return Err(Grund::RegeldateiFehlt),
                    Some(RegelStand::Ungueltig) => return Err(Grund::RegeldateiUngueltig),
                    Some(RegelStand::Gelesen(r)) => regel = Some(&**r),
                }
            }
            g = grundklasse(klassen, q, regel, Some(ordner_von(pfad)), None);
            kopf_anwenden(klassen, regel, &anfrage.kopf, &mut g, &mut befunde)?;
        }
        art => {
            let kennung = if art == Bereichsart::Keine {
                if anfrage.pfad != Feld::Fehlt || anfrage.bereich != Feld::Fehlt {
                    return Err(Grund::AnfrageForm);
                }
                None
            } else {
                match (&anfrage.pfad, &anfrage.bereich) {
                    (Feld::Fehlt, Feld::Null) => None,
                    (Feld::Fehlt, Feld::Text(b)) if kennung_form(b) => Some(b.as_str()),
                    _ => return Err(Grund::AnfrageForm),
                }
            };
            if q.nur
                .as_ref()
                .is_some_and(|nur| !kennung.is_some_and(|k| nur.iter().any(|n| n == k)))
            {
                return Err(Grund::AusserhalbAuswahl);
            }
            g = grundklasse(klassen, q, None, None, kennung);
        }
    }
    if let Some(hoeher) = untergrenzen.anheben(klassen, q, stueck, &g.klasse) {
        g.klasse = hoeher;
        g.herkunft = Datenherkunft::Untergrenze;
    }
    befunde.sort();
    Ok(Einstufung {
        einheit: Einheit {
            datenklasse: g.klasse,
            kunde: kunde_aus(g.kunden),
        },
        herkunft: g.herkunft,
        bereich: g.bereich,
        befunde,
        schreiben: q.schreiben,
    })
}
