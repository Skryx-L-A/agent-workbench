//! The class file of the admins (rule U1) and the export of the old stack (section 3.3).

use std::collections::{BTreeMap, BTreeSet};

use formate::kette::sha256_hex;
use serde_json::{Map, Value};

use crate::Fehler;
use crate::json;
use crate::klassen::Klassen;

/// The four class names of the old stack, the lowest first.
pub const ALTKLASSEN: [&str; 4] = ["PUBLIC", "INTERNAL", "CONFIDENTIAL", "CUSTOMER"];

/// Why a class file is invalid; checked in this order (section 3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grund {
    /// An unknown or missing key, or a wrong type.
    Form,
    /// `fassung` is not 1.
    Fassung,
    /// `altklassen` does not name exactly the four old names.
    AltklassenUnvollstaendig,
    /// A class the settings do not know.
    KlasseUnbekannt,
    /// The ranks of the targets of `altklassen` fall.
    AltklassenReihenfolge,
    /// `CUSTOMER` does not go to the highest class.
    AltklassenKunde,
    /// A path has not the form.
    PfadForm,
    /// A path lies in a locked folder.
    PfadGesperrt,
    /// A customer the settings do not know.
    KundeUnbekannt,
}

impl Grund {
    /// The code in the output, as in the schema (`fehler_ausgabe.grund`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Fassung => "fassung",
            Self::AltklassenUnvollstaendig => "altklassen-unvollstaendig",
            Self::KlasseUnbekannt => "klasse-unbekannt",
            Self::AltklassenReihenfolge => "altklassen-reihenfolge",
            Self::AltklassenKunde => "altklassen-kunde",
            Self::PfadForm => "pfad-form",
            Self::PfadGesperrt => "pfad-gesperrt",
            Self::KundeUnbekannt => "kunde-unbekannt",
        }
    }
}

/// One entry of `ordner`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eintrag {
    /// The class of the folder.
    pub klasse: String,
    /// The customers of the folder, sorted, without duplicates.
    pub kunden: Vec<String>,
    /// The entry may set its class below the old state (rule U6).
    pub senken: bool,
}

/// A checked class file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Klassendatei {
    /// The sha256 of the bytes of the file.
    pub sha256: String,
    /// Old class name to class, all four names.
    pub altklassen: BTreeMap<String, String>,
    /// Old customer id to customer key.
    pub altkunden: BTreeMap<String, String>,
    /// The class of a folder without entry: the field `vorgabe`, else the default class of the settings (rule U7).
    pub vorgabe: String,
    /// Folder path to entry.
    pub ordner: BTreeMap<String, Eintrag>,
}

/// The parts of a class file whose form is right, before the checks of the content.
struct Gelesen {
    fassung_eins: bool,
    altklassen: BTreeMap<String, String>,
    altkunden: BTreeMap<String, String>,
    vorgabe: Option<String>,
    ordner: BTreeMap<String, Eintrag>,
}

/// Whether a path of the class file has the form (rule U1, reason `pfad-form`): not empty, no `/` at the start or end, no empty
/// part, no `.` or `..`, no `\`, no control character.
#[must_use]
pub fn pfad_form(pfad: &str) -> bool {
    !pfad.is_empty()
        && !pfad.contains('\\')
        && !pfad.chars().any(char::is_control)
        && pfad.split('/').all(|t| !matches!(t, "" | "." | ".."))
}

/// The folding of a path part for the comparison with the locked names: lower case, and the long s as `s`.
fn gefaltet(teil: &str) -> String {
    teil.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c == '\u{17f}' { 's' } else { c })
        .collect()
}

/// Whether a path lies in a locked folder (rule U1, reason `pfad-gesperrt`): a part that is `90-secrets` or `_meta` after
/// folding, or that starts with `.`.
#[must_use]
pub fn pfad_gesperrt(pfad: &str) -> bool {
    pfad.split('/').any(|t| {
        let f = gefaltet(t);
        f == "90-secrets" || f == "_meta" || t.starts_with('.')
    })
}

/// One entry of `ordner` in the class file; `None` for a wrong form.
fn eintrag_lesen(wert: &Value) -> Option<Eintrag> {
    let Value::Object(objekt) = wert else {
        return None;
    };
    if !json::genau(objekt, &["klasse"], &["kunden", "senken"]) {
        return None;
    }
    let klasse = json::text(objekt.get("klasse"))?.to_owned();
    let kunden = match objekt.get("kunden") {
        None => Vec::new(),
        Some(liste) => json::text_liste(liste)?,
    };
    let senken = match objekt.get("senken") {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return None,
    };
    let kunden: BTreeSet<String> = kunden.into_iter().collect();
    Some(Eintrag {
        klasse,
        kunden: kunden.into_iter().collect(),
        senken,
    })
}

/// The form of the class file: the first reason of section 3.2.
fn form_lesen(oben: &Map<String, Value>) -> Option<Gelesen> {
    if !json::genau(
        oben,
        &["fassung", "altklassen", "ordner"],
        &["altkunden", "vorgabe"],
    ) {
        return None;
    }
    let altklassen = json::text_karte(oben.get("altklassen")?)?;
    let altkunden = match oben.get("altkunden") {
        None => BTreeMap::new(),
        Some(wert) => json::text_karte(wert)?,
    };
    let vorgabe = match oben.get("vorgabe") {
        None => None,
        Some(wert) => Some(wert.as_str()?.to_owned()),
    };
    let Value::Object(roh_ordner) = oben.get("ordner")? else {
        return None;
    };
    let mut ordner = BTreeMap::new();
    for (pfad, wert) in roh_ordner {
        ordner.insert(pfad.clone(), eintrag_lesen(wert)?);
    }
    Some(Gelesen {
        fassung_eins: json::ist_eins(oben.get("fassung")),
        altklassen,
        altkunden,
        vorgabe,
        ordner,
    })
}

/// The checks of the content after the form, in the order of section 3.2 from `fassung` on.
fn inhalt_pruefen(g: &Gelesen, klassen: &Klassen) -> Result<(), Grund> {
    if !g.fassung_eins {
        return Err(Grund::Fassung);
    }
    let alt = &g.altklassen;
    if alt.len() != ALTKLASSEN.len() || !ALTKLASSEN.iter().all(|a| alt.contains_key(*a)) {
        return Err(Grund::AltklassenUnvollstaendig);
    }
    let klasse_unbekannt = alt
        .values()
        .map(String::as_str)
        .chain(g.ordner.values().map(|e| e.klasse.as_str()))
        .chain(g.vorgabe.as_deref())
        .any(|k| klassen.rang(k).is_none());
    if klasse_unbekannt {
        return Err(Grund::KlasseUnbekannt);
    }
    let raenge: Vec<usize> = ALTKLASSEN
        .iter()
        .filter_map(|a| alt.get(*a).map(|k| klassen.rang_streng(k)))
        .collect();
    if !raenge.is_sorted() {
        return Err(Grund::AltklassenReihenfolge);
    }
    if alt.get("CUSTOMER").map(String::as_str) != Some(klassen.hoechste()) {
        return Err(Grund::AltklassenKunde);
    }
    if g.ordner.keys().any(|p| !pfad_form(p)) {
        return Err(Grund::PfadForm);
    }
    if g.ordner.keys().any(|p| pfad_gesperrt(p)) {
        return Err(Grund::PfadGesperrt);
    }
    let kunde_unbekannt = g
        .ordner
        .values()
        .flat_map(|e| e.kunden.iter())
        .chain(g.altkunden.values())
        .any(|k| !klassen.kunden.contains(k))
        || g.altkunden.keys().any(String::is_empty);
    if kunde_unbekannt {
        return Err(Grund::KundeUnbekannt);
    }
    Ok(())
}

/// Reads and checks a class file.
///
/// # Errors
///
/// [`Fehler::Unlesbar`] for bytes that are no JSON object or carry a duplicate key, [`Fehler::KlassendateiUngueltig`] with
/// the first reason of section 3.2.
pub fn klassendatei_lesen(bytes: &[u8], klassen: &Klassen) -> Result<Klassendatei, Fehler> {
    let unlesbar = || Fehler::Unlesbar("klassendatei");
    let Value::Object(oben) = json::lesen(bytes).map_err(|_| unlesbar())? else {
        return Err(unlesbar());
    };
    let g = form_lesen(&oben).ok_or(Fehler::KlassendateiUngueltig(Grund::Form))?;
    inhalt_pruefen(&g, klassen).map_err(Fehler::KlassendateiUngueltig)?;
    Ok(Klassendatei {
        sha256: sha256_hex(bytes),
        altklassen: g.altklassen,
        altkunden: g.altkunden,
        vorgabe: g.vorgabe.unwrap_or_else(|| klassen.stufe.clone()),
        ordner: g.ordner,
    })
}

/// One folder of the old state, translated: class and customers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IstEintrag {
    /// The class after `altklassen`; an unknown old name is the highest class.
    pub klasse: String,
    /// The customers after `altkunden`, sorted.
    pub kunden: Vec<String>,
}

/// The old state: an exact class per listed folder and one for every other folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IstStand {
    /// The sha256 of the bytes of the file.
    pub sha256: String,
    /// Folder path to its class; no inheritance.
    pub ordner: BTreeMap<String, IstEintrag>,
    /// The class of every folder without entry (`folder_default`).
    pub vorgabe: IstEintrag,
}

/// The new class of an old class name: the name without regard to case and outer blanks through `altklassen`, any other name
/// is the highest class (as `CUSTOMER` in the old gate).
fn altklasse(klassen: &Klassen, kd: &Klassendatei, name: &str) -> String {
    kd.altklassen
        .get(&name.trim().to_uppercase())
        .map_or_else(|| klassen.hoechste().to_owned(), Clone::clone)
}

/// One entry of the export; `None` for a wrong form.
fn ist_eintrag(wert: &Value, klassen: &Klassen, kd: &Klassendatei) -> Option<IstEintrag> {
    let Value::Object(objekt) = wert else {
        return None;
    };
    if !json::genau(objekt, &["class"], &["customers"]) {
        return None;
    }
    let name = json::text(objekt.get("class"))?;
    let alte_kunden = match objekt.get("customers") {
        None => Vec::new(),
        Some(liste) => json::text_liste(liste)?,
    };
    let kunden: BTreeSet<String> = alte_kunden
        .iter()
        .map(|k| kd.altkunden.get(k).unwrap_or(k).clone())
        .collect();
    Some(IstEintrag {
        klasse: altklasse(klassen, kd, name),
        kunden: kunden.into_iter().collect(),
    })
}

/// Reads the export of the old stack and translates it with the class file.
///
/// # Errors
///
/// [`Fehler::Unlesbar`] for every wrong form of section 3.3.
pub fn ist_lesen(bytes: &[u8], klassen: &Klassen, kd: &Klassendatei) -> Result<IstStand, Fehler> {
    let unlesbar = || Fehler::Unlesbar("ist-stand");
    let Value::Object(oben) = json::lesen(bytes).map_err(|_| unlesbar())? else {
        return Err(unlesbar());
    };
    if !json::genau(&oben, &["folders", "folder_default"], &[]) {
        return Err(unlesbar());
    }
    let Some(Value::Object(roh_ordner)) = oben.get("folders") else {
        return Err(unlesbar());
    };
    let mut ordner = BTreeMap::new();
    for (pfad, wert) in roh_ordner {
        let eintrag = ist_eintrag(wert, klassen, kd).ok_or_else(unlesbar)?;
        ordner.insert(pfad.clone(), eintrag);
    }
    let vorgabe = oben
        .get("folder_default")
        .and_then(|wert| ist_eintrag(wert, klassen, kd))
        .ok_or_else(unlesbar)?;
    Ok(IstStand {
        sha256: sha256_hex(bytes),
        ordner,
        vorgabe,
    })
}
