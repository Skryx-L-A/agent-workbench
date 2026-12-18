//! The pure calculation of the transition (rules U2 to U8): no file, no clock, no environment.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use formate::kette::{kanonisch, sha256_hex};
use serde_json::{Map, Value};

use crate::Fehler;
use crate::eingabe::{ALTKLASSEN, IstStand, Klassendatei, pfad_form, pfad_gesperrt};
use crate::json;
use crate::klassen::Klassen;

/// A raw frontmatter value as `notiz-kern parse` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Roh {
    /// A text value.
    Text(String),
    /// A list value.
    Liste(Vec<String>),
}

/// The head of a note, as far as the transition reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kopf {
    /// The note has no frontmatter.
    Fehlt,
    /// The bytes are no UTF-8 or `notiz-kern` cannot read the head (rule U8).
    Unlesbar,
    /// The two fields that count; `None` when the field is absent.
    Felder {
        /// The field `datenklasse`.
        datenklasse: Option<Roh>,
        /// The field `kunde`.
        kunde: Option<Roh>,
    },
}

/// One unit of the corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Einheit {
    /// The vault-relative path, the key of the unit.
    pub rel: String,
    /// The sha256 of the bytes of the note.
    pub sha256: String,
    /// The head.
    pub kopf: Kopf,
}

/// Where a folder class comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herkunft {
    /// An entry of the class file.
    Zuordnung,
    /// An additional entry needed for the old state (rule U5).
    IstStand,
    /// No entry: the default class (rule U7).
    Vorgabe,
}

impl Herkunft {
    /// The code in the files and outputs.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Zuordnung => "zuordnung",
            Self::IstStand => "ist-stand",
            Self::Vorgabe => "vorgabe",
        }
    }

    /// The origin of a code; `None` for any other text.
    #[must_use]
    pub fn aus_code(code: &str) -> Option<Self> {
        match code {
            "zuordnung" => Some(Self::Zuordnung),
            "ist-stand" => Some(Self::IstStand),
            "vorgabe" => Some(Self::Vorgabe),
            _ => None,
        }
    }
}

/// The kind of a finding (section 4). The variants stand in the order of their codes, so that the derived order is the
/// order of the outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BefundArt {
    /// The head class lies below the folder class and does not count.
    KopfNiedriger,
    /// The head class is unknown and counts as the highest class.
    KopfUnbekannt,
    /// The head is unreadable; the note gets the highest class.
    KopfUnlesbar,
    /// A customer of the head is not known to the settings.
    KundeUnbekannt,
    /// An explicit entry lies below the old state without `senken` (blocks `apply`).
    NiedrigerAlsHeute,
    /// A folder with units has no entry.
    OhneEintrag,
}

impl BefundArt {
    /// The code in the output.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::KopfNiedriger => "kopf-niedriger",
            Self::KopfUnbekannt => "kopf-unbekannt",
            Self::KopfUnlesbar => "kopf-unlesbar",
            Self::KundeUnbekannt => "kunde-unbekannt",
            Self::NiedrigerAlsHeute => "niedriger-als-heute",
            Self::OhneEintrag => "ohne-eintrag",
        }
    }

    /// Whether the finding blocks `apply`.
    #[must_use]
    pub fn blockiert(self) -> bool {
        self == Self::NiedrigerAlsHeute
    }
}

/// One finding: kind and folder or note path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Befund {
    /// The kind.
    pub art: BefundArt,
    /// The folder or the note.
    pub rel: String,
}

/// The result for one folder with units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ordnerzeile {
    /// The folder.
    pub rel: String,
    /// Its class after rule U6.
    pub klasse: String,
    /// Its customers.
    pub kunden: Vec<String>,
    /// The origin of the nearest entry of the rule file.
    pub herkunft: Herkunft,
    /// The class of the old state, `None` without it.
    pub ist: Option<String>,
}

/// One entry of the rule file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regel {
    /// The class.
    pub klasse: String,
    /// The customers, sorted.
    pub kunden: Vec<String>,
    /// `Zuordnung` or `IstStand`, never `Vorgabe`.
    pub herkunft: Herkunft,
    /// Written only as `true`.
    pub senken: bool,
}

/// The rule file (section 3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regeldatei {
    /// The sha256 of the class file.
    pub klassen_sha256: String,
    /// The class of a folder without entry; always set.
    pub vorgabe: String,
    /// Old class name to class.
    pub altklassen: BTreeMap<String, String>,
    /// Old customer id to customer key.
    pub altkunden: BTreeMap<String, String>,
    /// Folder path to entry.
    pub ordner: BTreeMap<String, Regel>,
}

impl Regeldatei {
    /// The bytes of the file: RFC 8785, then `\n`.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let ordner: Map<String, Value> = self
            .ordner
            .iter()
            .map(|(pfad, regel)| (pfad.clone(), regel.als_json()))
            .collect();
        datei_bytes(&serde_json::json!({
            "fassung": 1,
            "klassen_sha256": self.klassen_sha256,
            "vorgabe": self.vorgabe,
            "altklassen": self.altklassen,
            "altkunden": self.altkunden,
            "ordner": ordner,
        }))
    }

    /// The class file view that translates an export of the old stack with the maps of this rule file; the check command has
    /// no class file, only this one. `ordner` stays empty.
    #[must_use]
    pub fn als_klassendatei(&self) -> Klassendatei {
        Klassendatei {
            sha256: self.klassen_sha256.clone(),
            altklassen: self.altklassen.clone(),
            altkunden: self.altkunden.clone(),
            vorgabe: self.vorgabe.clone(),
            ordner: BTreeMap::new(),
        }
    }

    /// Reads a rule file written by this program.
    ///
    /// # Errors
    ///
    /// [`Fehler::Unlesbar`] for any other form, also an unknown key.
    pub fn lesen(bytes: &[u8], klassen: &Klassen) -> Result<Self, Fehler> {
        let unlesbar = || Fehler::Unlesbar("regeldatei");
        let Value::Object(oben) = json::lesen(bytes).map_err(|_| unlesbar())? else {
            return Err(unlesbar());
        };
        regeldatei_aus(&oben, klassen).ok_or_else(unlesbar)
    }
}

/// The stamp of one unit (section 3.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stempel {
    /// The note.
    pub rel: String,
    /// The sha256 of the note at the run.
    pub sha256: String,
    /// The folder class.
    pub geerbt: String,
    /// The head class, only when it is above `geerbt`.
    pub klasse: Option<String>,
    /// Customers of folder and head.
    pub kunden: Vec<String>,
    /// The origin of the folder class.
    pub herkunft: Herkunft,
}

/// The class stamps (section 3.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Klassenstand {
    /// The sha256 of the rule file the stamps were made with.
    pub regeln_sha256: String,
    /// One stamp per unit, sorted by `rel`.
    pub einheiten: Vec<Stempel>,
}

impl Klassenstand {
    /// The bytes of the file: RFC 8785, then `\n`.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        let einheiten: Vec<Value> = self.einheiten.iter().map(Stempel::als_json).collect();
        datei_bytes(&serde_json::json!({
            "fassung": 1,
            "regeln_sha256": self.regeln_sha256,
            "einheiten": einheiten,
        }))
    }

    /// Reads a stamp file written by this program.
    ///
    /// # Errors
    ///
    /// [`Fehler::Unlesbar`] for any other form.
    pub fn lesen(bytes: &[u8], klassen: &Klassen) -> Result<Self, Fehler> {
        let unlesbar = || Fehler::Unlesbar("klassenstand");
        let Value::Object(oben) = json::lesen(bytes).map_err(|_| unlesbar())? else {
            return Err(unlesbar());
        };
        klassenstand_aus(&oben, klassen).ok_or_else(unlesbar)
    }
}

/// The whole result of a calculation; `plan` prints it, `apply` writes its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rechnung {
    /// One line per folder with units, sorted.
    pub ordner: Vec<Ordnerzeile>,
    /// The findings, sorted by `rel`, then kind, without duplicates.
    pub befunde: Vec<Befund>,
    /// The rule file to write.
    pub regeldatei: Regeldatei,
    /// The stamps to write.
    pub klassenstand: Klassenstand,
}

impl Rechnung {
    /// Whether a finding blocks `apply`.
    #[must_use]
    pub fn blockiert(&self) -> bool {
        self.befunde.iter().any(|b| b.art.blockiert())
    }
}

/// The folder of a note: the part of `rel` before the last `/`, the root `""` otherwise.
#[must_use]
pub fn ordner_von(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(ordner, _)| ordner)
}

/// The key of the entry with the longest prefix by whole parts that covers `ordner`, if any (rule U2).
#[must_use]
pub fn naechster<'a, V>(eintraege: &'a BTreeMap<String, V>, ordner: &str) -> Option<&'a str> {
    // The covering entries are `ordner` itself and every prefix that ends before a `/`; the longest one comes first.
    let mut kandidat = ordner;
    loop {
        if let Some((schluessel, _)) = eintraege.get_key_value(kandidat) {
            return Some(schluessel.as_str());
        }
        kandidat = &kandidat[..kandidat.rfind('/')?];
    }
}

/// Calculates folder classes, rule file, stamps and findings (rules U2 to U8).
#[must_use]
pub fn rechnen(
    klassen: &Klassen,
    kd: &Klassendatei,
    ist: Option<&IstStand>,
    einheiten: &[Einheit],
) -> Rechnung {
    let mut befunde = Vec::new();
    let ordner_mit = ordner_mit_einheiten(einheiten);
    let mut ergebnis: BTreeMap<String, Ordnerzeile> = ordner_mit
        .iter()
        .map(|o| (o.clone(), ordnerzeile(klassen, kd, ist, o, &mut befunde)))
        .collect();
    let regeln = regeln_bauen(kd, &ordner_mit, &ergebnis);
    for zeile in ergebnis.values_mut() {
        zeile.herkunft = naechster(&regeln, &zeile.rel)
            .and_then(|n| regeln.get(n))
            .map_or(Herkunft::Vorgabe, |r| r.herkunft);
    }
    let regeldatei = Regeldatei {
        klassen_sha256: kd.sha256.clone(),
        vorgabe: kd.vorgabe.clone(),
        altklassen: kd.altklassen.clone(),
        altkunden: kd.altkunden.clone(),
        ordner: regeln,
    };
    let mut sortiert: Vec<&Einheit> = einheiten.iter().collect();
    sortiert.sort_by(|a, b| a.rel.cmp(&b.rel));
    let stempel_liste = sortiert
        .into_iter()
        .map(|e| stempel(klassen, &regeldatei, e, &mut befunde))
        .collect();
    befunde.sort_by(|a, b| (&a.rel, a.art).cmp(&(&b.rel, b.art)));
    befunde.dedup();
    let klassenstand = Klassenstand {
        regeln_sha256: sha256_hex(&regeldatei.bytes()),
        einheiten: stempel_liste,
    };
    Rechnung {
        ordner: ergebnis.into_values().collect(),
        befunde,
        regeldatei,
        klassenstand,
    }
}

/// The stamp of one unit from the rule file and its head (rules U2 to U4, U8); the check command uses the same function.
pub fn stempel(
    klassen: &Klassen,
    regeln: &Regeldatei,
    einheit: &Einheit,
    befunde: &mut Vec<Befund>,
) -> Stempel {
    let regel =
        naechster(&regeln.ordner, ordner_von(&einheit.rel)).and_then(|n| regeln.ordner.get(n));
    let (geerbt, ordner_kunden, herkunft) = match regel {
        Some(r) => (r.klasse.clone(), r.kunden.clone(), r.herkunft),
        None => (regeln.vorgabe.clone(), Vec::new(), Herkunft::Vorgabe),
    };
    let (aus_kopf, kunden_aus_kopf) = kopf_lesen(klassen, regeln, einheit, befunde);
    let mut klasse = None;
    if let Some(k) = aus_kopf {
        match klassen.rang_streng(&k).cmp(&klassen.rang_streng(&geerbt)) {
            Ordering::Greater => klasse = Some(k),
            Ordering::Less => befunde.push(befund(BefundArt::KopfNiedriger, &einheit.rel)),
            Ordering::Equal => {}
        }
    }
    let kunden: BTreeSet<String> = ordner_kunden.into_iter().chain(kunden_aus_kopf).collect();
    Stempel {
        rel: einheit.rel.clone(),
        sha256: einheit.sha256.clone(),
        geerbt,
        klasse,
        kunden: kunden.into_iter().collect(),
        herkunft,
    }
}

fn befund(art: BefundArt, rel: &str) -> Befund {
    Befund {
        art,
        rel: rel.to_owned(),
    }
}

/// The bytes of a file: RFC 8785, then `\n`.
fn datei_bytes(wert: &Value) -> Vec<u8> {
    // `kanonisch` fails only for a number that is no finite double; the files of the transition hold whole numbers only.
    let mut text = kanonisch(wert).unwrap_or_default();
    text.push('\n');
    text.into_bytes()
}

impl Regel {
    fn als_json(&self) -> Value {
        let mut wert = serde_json::json!({
            "klasse": self.klasse,
            "kunden": self.kunden,
            "herkunft": self.herkunft.code(),
        });
        if self.senken {
            wert["senken"] = Value::Bool(true);
        }
        wert
    }
}

impl Stempel {
    fn als_json(&self) -> Value {
        serde_json::json!({
            "rel": self.rel,
            "sha256": self.sha256,
            "geerbt": self.geerbt,
            "klasse": self.klasse,
            "kunden": self.kunden,
            "herkunft": self.herkunft.code(),
        })
    }
}

/// The folders with units, the root first, then by depth and name.
fn ordner_mit_einheiten(einheiten: &[Einheit]) -> Vec<String> {
    let menge: BTreeSet<&str> = einheiten.iter().map(|e| ordner_von(&e.rel)).collect();
    let mut liste: Vec<&str> = menge.into_iter().collect();
    liste.sort_by_key(|o| ((!o.is_empty()).then(|| o.matches('/').count()), *o));
    liste.into_iter().map(str::to_owned).collect()
}

/// Class and customers of a folder after the nearest entry of `regeln`, else the default class (rule U2).
fn ordner_klasse(
    regeln: &BTreeMap<String, Regel>,
    vorgabe: &str,
    ordner: &str,
) -> (String, Vec<String>) {
    match naechster(regeln, ordner).and_then(|n| regeln.get(n)) {
        Some(r) => (r.klasse.clone(), r.kunden.clone()),
        None => (vorgabe.to_owned(), Vec::new()),
    }
}

/// The line of one folder: class file, then old state (rules U2, U6, U7).
fn ordnerzeile(
    klassen: &Klassen,
    kd: &Klassendatei,
    ist: Option<&IstStand>,
    ordner: &str,
    befunde: &mut Vec<Befund>,
) -> Ordnerzeile {
    let n = naechster(&kd.ordner, ordner);
    let eintrag = n.and_then(|k| kd.ordner.get(k));
    let soll = eintrag.map_or(kd.vorgabe.as_str(), |e| e.klasse.as_str());
    let mut klasse = soll.to_owned();
    let mut kunden = eintrag.map_or_else(Vec::new, |e| e.kunden.clone());
    let mut herkunft = if n.is_some() {
        Herkunft::Zuordnung
    } else {
        Herkunft::Vorgabe
    };
    let mut alt = None;
    if let Some(ist) = ist {
        let i = ist.ordner.get(ordner).unwrap_or(&ist.vorgabe);
        alt = Some(i.klasse.clone());
        if !eintrag.is_some_and(|e| e.senken) {
            if klassen.rang_streng(&i.klasse) > klassen.rang_streng(soll) {
                if n.is_some() {
                    befunde.push(befund(BefundArt::NiedrigerAlsHeute, ordner));
                }
                klasse.clone_from(&i.klasse);
                herkunft = Herkunft::IstStand;
            }
            if i.kunden.iter().any(|k| !kunden.contains(k)) {
                let menge: BTreeSet<String> = kunden.iter().chain(&i.kunden).cloned().collect();
                kunden = menge.into_iter().collect();
                herkunft = Herkunft::IstStand;
            }
        }
    }
    if n.is_none() {
        befunde.push(befund(BefundArt::OhneEintrag, ordner));
    }
    Ordnerzeile {
        rel: ordner.to_owned(),
        klasse,
        kunden,
        herkunft,
        ist: alt,
    }
}

/// The rule file entries: every entry of the class file, then the additional entries (rules U5, U6).
fn regeln_bauen(
    kd: &Klassendatei,
    ordner_mit: &[String],
    ergebnis: &BTreeMap<String, Ordnerzeile>,
) -> BTreeMap<String, Regel> {
    let mut regeln = BTreeMap::new();
    for (pfad, e) in &kd.ordner {
        let (klasse, kunden) = ergebnis.get(pfad).map_or_else(
            || (e.klasse.clone(), e.kunden.clone()),
            |z| (z.klasse.clone(), z.kunden.clone()),
        );
        regeln.insert(
            pfad.clone(),
            Regel {
                klasse,
                kunden,
                herkunft: Herkunft::Zuordnung,
                senken: e.senken,
            },
        );
    }
    for ordner in ordner_mit {
        let Some(z) = ergebnis.get(ordner) else {
            continue;
        };
        let (klasse, kunden) = ordner_klasse(&regeln, &kd.vorgabe, ordner);
        if klasse != z.klasse || kunden != z.kunden {
            let senken = naechster(&kd.ordner, ordner)
                .and_then(|n| kd.ordner.get(n))
                .is_some_and(|e| e.senken);
            regeln.insert(
                ordner.clone(),
                Regel {
                    klasse: z.klasse.clone(),
                    kunden: z.kunden.clone(),
                    herkunft: Herkunft::IstStand,
                    senken,
                },
            );
        }
    }
    regeln
}

/// The class of the head and the customers of the head (rules U3, U4, U8).
fn kopf_lesen(
    klassen: &Klassen,
    regeln: &Regeldatei,
    einheit: &Einheit,
    befunde: &mut Vec<Befund>,
) -> (Option<String>, Vec<String>) {
    let (datenklasse, kunde) = match &einheit.kopf {
        Kopf::Unlesbar => {
            befunde.push(befund(BefundArt::KopfUnlesbar, &einheit.rel));
            return (Some(klassen.hoechste().to_owned()), Vec::new());
        }
        Kopf::Fehlt => return (None, Vec::new()),
        Kopf::Felder { datenklasse, kunde } => (datenklasse, kunde),
    };
    let klasse = datenklasse
        .as_ref()
        .map(|w| kopf_klasse(klassen, regeln, w, &einheit.rel, befunde));
    let mut kunden = BTreeSet::new();
    for roh in kunde.as_ref().map(kopf_kunden).unwrap_or_default() {
        let neu = regeln.altkunden.get(&roh).cloned().unwrap_or(roh);
        if !klassen.kunden.contains(&neu) {
            befunde.push(befund(BefundArt::KundeUnbekannt, &einheit.rel));
        }
        kunden.insert(neu);
    }
    (klasse, kunden.into_iter().collect())
}

/// The class a head value names: an old name through `altklassen`, a class of the settings as written, else the highest class.
fn kopf_klasse(
    klassen: &Klassen,
    regeln: &Regeldatei,
    wert: &Roh,
    rel: &str,
    befunde: &mut Vec<Befund>,
) -> String {
    if let Roh::Text(text) = wert {
        let text = text.trim();
        if let Some(klasse) = regeln.altklassen.get(&text.to_uppercase()) {
            return klasse.clone();
        }
        if klassen.rang(text).is_some() {
            return text.to_owned();
        }
    }
    befunde.push(befund(BefundArt::KopfUnbekannt, rel));
    klassen.hoechste().to_owned()
}

/// The customer ids a head value names: a text with commas or a list; `-` as the whole text means no customer.
fn kopf_kunden(wert: &Roh) -> Vec<String> {
    match wert {
        Roh::Text(text) if text.trim() == "-" => Vec::new(),
        Roh::Text(text) => text
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect(),
        Roh::Liste(liste) => liste.iter().map(|t| t.trim().to_owned()).collect(),
    }
}

/// A non-empty list of customers without duplicates.
fn kundenliste(wert: &Value) -> Option<Vec<String>> {
    let liste = json::text_liste(wert)?;
    let gueltig = {
        let menge: BTreeSet<&String> = liste.iter().collect();
        menge.len() == liste.len() && liste.iter().all(|k| !k.is_empty())
    };
    gueltig.then_some(liste)
}

fn regel_lesen(wert: &Value, klassen: &Klassen) -> Option<Regel> {
    let Value::Object(objekt) = wert else {
        return None;
    };
    if !json::genau(objekt, &["klasse", "kunden", "herkunft"], &["senken"]) {
        return None;
    }
    let herkunft = match Herkunft::aus_code(json::text(objekt.get("herkunft"))?)? {
        Herkunft::Vorgabe => return None,
        h => h,
    };
    let senken = match objekt.get("senken") {
        None => false,
        Some(Value::Bool(true)) => true,
        Some(_) => return None,
    };
    Some(Regel {
        klasse: json::text(objekt.get("klasse"))
            .filter(|k| klassen.rang(k).is_some())?
            .to_owned(),
        kunden: kundenliste(objekt.get("kunden")?)?,
        herkunft,
        senken,
    })
}

/// The rule file of its bytes; `None` for any form but its own. The key `""` is allowed: it is the additional entry of the root.
fn regeldatei_aus(oben: &Map<String, Value>, klassen: &Klassen) -> Option<Regeldatei> {
    let pflicht = [
        "fassung",
        "klassen_sha256",
        "vorgabe",
        "altklassen",
        "altkunden",
        "ordner",
    ];
    if !json::genau(oben, &pflicht, &[]) || !json::ist_eins(oben.get("fassung")) {
        return None;
    }
    let altklassen = json::text_karte(oben.get("altklassen")?)?;
    let vollstaendig = altklassen.len() == ALTKLASSEN.len()
        && ALTKLASSEN.iter().all(|a| altklassen.contains_key(*a));
    if !vollstaendig || altklassen.values().any(|k| klassen.rang(k).is_none()) {
        return None;
    }
    let Value::Object(roh_ordner) = oben.get("ordner")? else {
        return None;
    };
    let mut ordner = BTreeMap::new();
    for (pfad, wert) in roh_ordner {
        let form_gut = pfad.is_empty() || pfad_form(pfad);
        if !form_gut || pfad_gesperrt(pfad) {
            return None;
        }
        ordner.insert(pfad.clone(), regel_lesen(wert, klassen)?);
    }
    Some(Regeldatei {
        klassen_sha256: json::text(oben.get("klassen_sha256"))
            .filter(|s| json::ist_sha256(s))?
            .to_owned(),
        vorgabe: json::text(oben.get("vorgabe"))
            .filter(|k| klassen.rang(k).is_some())?
            .to_owned(),
        altklassen,
        altkunden: json::text_karte(oben.get("altkunden")?)?,
        ordner,
    })
}

fn stempel_lesen(wert: &Value, klassen: &Klassen) -> Option<Stempel> {
    let Value::Object(objekt) = wert else {
        return None;
    };
    let pflicht = ["rel", "sha256", "geerbt", "klasse", "kunden", "herkunft"];
    if !json::genau(objekt, &pflicht, &[]) {
        return None;
    }
    let bekannt = |k: &&str| klassen.rang(k).is_some();
    let klasse = match objekt.get("klasse")? {
        Value::Null => None,
        Value::String(k) => Some(Some(k.as_str()).filter(bekannt)?.to_owned()),
        _ => return None,
    };
    Some(Stempel {
        rel: json::text(objekt.get("rel"))
            .filter(|r| !r.is_empty())?
            .to_owned(),
        sha256: json::text(objekt.get("sha256"))
            .filter(|s| json::ist_sha256(s))?
            .to_owned(),
        geerbt: json::text(objekt.get("geerbt"))
            .filter(|k| klassen.rang(k).is_some())?
            .to_owned(),
        klasse,
        kunden: kundenliste(objekt.get("kunden")?)?,
        herkunft: Herkunft::aus_code(json::text(objekt.get("herkunft"))?)?,
    })
}

/// The stamps of its bytes; `None` for any other form, also for stamps that are not sorted by `rel` without duplicates.
fn klassenstand_aus(oben: &Map<String, Value>, klassen: &Klassen) -> Option<Klassenstand> {
    if !json::genau(oben, &["fassung", "regeln_sha256", "einheiten"], &[])
        || !json::ist_eins(oben.get("fassung"))
    {
        return None;
    }
    let Value::Array(roh) = oben.get("einheiten")? else {
        return None;
    };
    let einheiten = roh
        .iter()
        .map(|w| stempel_lesen(w, klassen))
        .collect::<Option<Vec<Stempel>>>()?;
    if einheiten.windows(2).any(|w| w[0].rel >= w[1].rel) {
        return None;
    }
    Some(Klassenstand {
        regeln_sha256: json::text(oben.get("regeln_sha256"))
            .filter(|s| json::ist_sha256(s))?
            .to_owned(),
        einheiten,
    })
}
