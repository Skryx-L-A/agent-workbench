//! Reads the settings file: stages 1 to 47 of contract 2.
//!
//! Every check records the violation it finds. At the end the lowest stage wins, so the code is the
//! one of the first stage in the order of the contract, whatever the position in the file.

use std::collections::HashSet;
use std::hash::Hash;

use crate::Fehler;
use crate::effort::{self, EffortGrenze};
use crate::fassung3;
use crate::ist_kennung;
use crate::json::{self, Wert, feld};
use crate::netz;
use crate::rollen;
use crate::schreiben::{self, Ort, Schreibregel, Vorbelegung};
use crate::sortierung::{self, LlmSortierung};
use crate::typen::{
    Einstellungen, Freigabe, Gruppe, Kunde, KundendatenAnCloud, Leseklasse, McpServer, Rollenzeile,
    Route, Routenart, Werkzeug, Zugriff,
};

/// The default of `frist_ms` of a server (contract 2, block `mcp`).
const MCP_FRIST_VORGABE_MS: u64 = 60_000;
/// The default of `einloesefrist_ms` of a server: 5 minutes (contract 2, block `mcp`).
const MCP_EINLOESEFRIST_VORGABE_MS: u64 = 300_000;

const GROESSE_MAX: usize = 65536;
const OBEN: [&str; 6] = [
    "fassung",
    "klassen",
    "vorgabestufe",
    "routen",
    "kunden",
    "kundendaten_an_cloud",
];
const OBEN_2: [&str; 9] = [
    "fassung",
    "klassen",
    "vorgabestufe",
    "routen",
    "kunden",
    "kundendaten_an_cloud",
    "mcp",
    "harness",
    "effort",
];
const OBEN_3: [&str; 18] = [
    "fassung",
    "klassen",
    "vorgabestufe",
    "routen",
    "kunden",
    "kundendaten_an_cloud",
    "mcp",
    "harness",
    "effort",
    "leseklassen",
    "herabstufen",
    "rollen",
    "gruppen",
    "llm_sortierung",
    "schreiben",
    "orte",
    "strenge_klassen",
    "geteilte_raeume",
];
const MCP_SERVER: [&str; 8] = [
    "lesen",
    "schreiben",
    "umkehrbar",
    "freigabe",
    "frist_ms",
    "einloesefrist_ms",
    "review_by",
    "inventar_freigegeben",
];
const HARNESS: [&str; 1] = ["copilot"];
const HARNESS_COPILOT: [&str; 1] = ["werkzeuge_ohne_rueckfrage"];
const FRIST_MAX: i128 = 86_400_000;
const ROUTE: [&str; 3] = ["schluessel", "art", "klasse"];
const ROUTE_2: [&str; 7] = [
    "schluessel",
    "art",
    "klasse",
    "ziel",
    "modell",
    "netzziele",
    "eingeschraenktes_token",
];
const ROUTE_3: [&str; 9] = [
    "schluessel",
    "art",
    "klasse",
    "ziel",
    "modell",
    "netzziele",
    "eingeschraenktes_token",
    "ziel_oeffentlich",
    "protokoll_pfad_voll",
];
const KUNDE: [&str; 3] = ["schluessel", "erlaubt", "verboten"];
const KUNDENDATEN: [&str; 2] = ["vorgabe", "freigaben"];
const FREIGABE: [&str; 2] = ["route", "kunde"];

/// Reads the bytes of a settings file.
///
/// # Errors
/// Returns the [`Fehler`] of the lowest stage of contract 2 that the file violates.
pub fn lesen(bytes: &[u8]) -> Result<Einstellungen, Fehler> {
    if bytes.len() > GROESSE_MAX {
        return Err(Fehler::ZuGross);
    }
    let wert = json::lesen(bytes).map_err(|_| Fehler::JsonUngueltig)?;
    let Wert::Objekt(felder) = wert else {
        return Err(Fehler::JsonUngueltig);
    };
    let mut befund = Befund::default();
    let mut roh = Roh::formlesen(&felder, &mut befund);
    roh.querverweise(&mut befund);
    befund.ergebnis()?;
    Ok(roh.fertig())
}

/// Every violation found in one file.
#[derive(Default)]
pub(crate) struct Befund {
    fehler: Vec<Fehler>,
}

impl Befund {
    pub(crate) fn melde(&mut self, fehler: Fehler) {
        self.fehler.push(fehler);
    }

    fn ergebnis(self) -> Result<(), Fehler> {
        match self.fehler.into_iter().min_by_key(Fehler::stufe) {
            Some(fehler) => Err(fehler),
            None => Ok(()),
        }
    }
}

/// The file in its parts. Missing or wrong parts keep a placeholder; the recorded violation decides.
struct Roh {
    fassung: u8,
    klassen: Vec<String>,
    vorgabestufe: Option<String>,
    routen: Vec<Route>,
    kunden: Vec<Kunde>,
    freigaben: Vec<Freigabe>,
    copilot_ohne_rueckfrage: Vec<Werkzeug>,
    mcp: Vec<McpServer>,
    effort: Vec<EffortGrenze>,
    leseklassen: Vec<Leseklasse>,
    herabstufen: bool,
    geteilte_raeume: bool,
    strenge_klassen: Vec<String>,
    rollen: Vec<Rollenzeile>,
    gruppen: Vec<Gruppe>,
    llm_sortierung: Option<LlmSortierung>,
    vorbelegung_mensch: Vorbelegung,
    schreibregeln: Vec<Schreibregel>,
    orte: Vec<Ort>,
    harness_block: bool,
}

impl Roh {
    fn formlesen(felder: &[(String, Wert)], befund: &mut Befund) -> Self {
        let bezug = bezugsfassung(felder);
        let zwei = bezug >= 2;
        let drei = bezug == 3;
        let oben: &[&str] = match bezug {
            3 => &OBEN_3,
            2 => &OBEN_2,
            _ => &OBEN,
        };
        unbekannte(felder, oben, befund);
        fassung(felder, befund);
        let klassen = klassen(felder, befund);
        let vorgabestufe = vorgabestufe(felder, befund);
        let routen = routen(felder, bezug, befund);
        let kunden = kunden(felder, befund);
        let freigaben = kundendaten(felder, befund);
        let mut copilot_ohne_rueckfrage = Vec::new();
        let mut mcp_server = Vec::new();
        let mut effort = Vec::new();
        let mut leseklassen = Vec::new();
        let mut herabstufen = false;
        let mut geteilte_raeume = false;
        let mut strenge_klassen = Vec::new();
        let mut rollen_zeilen = Vec::new();
        let mut gruppen_liste = Vec::new();
        let mut llm_sortierung = None;
        let mut vorbelegung_mensch = Vorbelegung::Auto;
        let mut schreibregeln = Vec::new();
        let mut orte = Vec::new();
        if zwei {
            mcp_server = mcp(felder, befund);
            copilot_ohne_rueckfrage = harness(felder, befund);
            effort = effort::block(felder, befund);
        }
        if drei {
            leseklassen = fassung3::leseklassen(felder, befund);
            herabstufen = fassung3::herabstufen(felder, befund);
            geteilte_raeume = fassung3::geteilte_raeume(felder, befund);
            strenge_klassen = fassung3::strenge_klassen(felder, befund);
            rollen_zeilen = rollen::rollen(felder, befund);
            gruppen_liste = rollen::gruppen(felder, befund);
            llm_sortierung = sortierung::feld_lesen(felder, befund);
            (vorbelegung_mensch, schreibregeln) = schreiben::block(felder, befund);
            orte = schreiben::orte(felder, befund);
        }
        Self {
            fassung: bezug,
            klassen,
            vorgabestufe,
            routen,
            kunden,
            freigaben,
            copilot_ohne_rueckfrage,
            mcp: mcp_server,
            effort,
            leseklassen,
            herabstufen,
            geteilte_raeume,
            strenge_klassen,
            rollen: rollen_zeilen,
            gruppen: gruppen_liste,
            llm_sortierung,
            vorbelegung_mensch,
            schreibregeln,
            orte,
            // the block `harness` stands in the file (version 2 or newer): "Lauf starten" then starts under Linux only the
            // harnesses it names (contract 2, section "Fassung 2: Block `harness`", lock of the read tool)
            harness_block: zwei && felder.iter().any(|(name, _)| name == "harness"),
        }
    }

    /// The references between the parts: stages 12 to 17.
    fn querverweise(&mut self, befund: &mut Befund) {
        for route in &self.routen {
            if !self.klassen.contains(&route.klasse) {
                befund.melde(Fehler::KlasseUnbekannt);
            }
        }
        for kunde in &self.kunden {
            for name in kunde.erlaubt.iter().chain(&kunde.verboten) {
                if !self.routen.iter().any(|route| route.schluessel == *name) {
                    befund.melde(Fehler::RouteUnbekannt);
                }
            }
        }
        for freigabe in &self.freigaben {
            match self
                .routen
                .iter()
                .find(|route| route.schluessel == freigabe.route)
            {
                None => befund.melde(Fehler::RouteUnbekannt),
                Some(route) if route.art == Routenart::Lokal => {
                    befund.melde(Fehler::FreigabeRouteLokal);
                }
                Some(_) => {}
            }
            if !self
                .kunden
                .iter()
                .any(|kunde| kunde.schluessel == freigabe.kunde)
            {
                befund.melde(Fehler::KundeUnbekannt);
            }
        }
        if let Some(name) = &self.vorgabestufe
            && !self.klassen.contains(name)
        {
            befund.melde(Fehler::VorgabestufeUnbekannt);
        }
        effort::querverweise(&self.effort, &self.klassen, befund);
        fassung3::querverweise(&self.leseklassen, &self.klassen, befund);
        fassung3::strenge_querverweise(&self.strenge_klassen, &self.klassen, &self.routen, befund);
        sortierung::querverweise(self.llm_sortierung.as_ref(), &self.routen, befund);
        schreiben::querverweise(&self.schreibregeln, &mut self.orte, &self.klassen, befund);
    }

    /// The typed view. Called only when no violation was recorded.
    fn fertig(mut self) -> Einstellungen {
        for route in &mut self.routen {
            route.rang = self
                .klassen
                .iter()
                .position(|klasse| *klasse == route.klasse)
                .unwrap_or(0);
        }
        let vorgabe_rang = match &self.vorgabestufe {
            Some(name) => self
                .klassen
                .iter()
                .position(|klasse| klasse == name)
                .unwrap_or(0),
            None => self.klassen.len().saturating_sub(1),
        };
        Einstellungen {
            fassung: self.fassung,
            klassen: self.klassen,
            vorgabe_rang,
            routen: self.routen,
            kunden: self.kunden,
            kundendaten_an_cloud: KundendatenAnCloud {
                freigaben: self.freigaben,
            },
            copilot_ohne_rueckfrage: self.copilot_ohne_rueckfrage,
            mcp: self.mcp,
            effort: self.effort,
            leseklassen: self.leseklassen,
            herabstufen: self.herabstufen,
            geteilte_raeume: self.geteilte_raeume,
            strenge_klassen: self.strenge_klassen,
            rollen: self.rollen,
            gruppen: self.gruppen,
            llm_sortierung: self.llm_sortierung,
            vorbelegung_mensch: self.vorbelegung_mensch,
            schreibregeln: self.schreibregeln,
            orte: self.orte,
            harness_block: self.harness_block,
        }
    }
}

pub(crate) fn unbekannte(felder: &[(String, Wert)], erlaubt: &[&str], befund: &mut Befund) {
    if felder
        .iter()
        .any(|(name, _)| !erlaubt.contains(&name.as_str()))
    {
        befund.melde(Fehler::SchluesselUnbekannt);
    }
}

/// A required key: records stage 5 when it is missing.
pub(crate) fn pflicht<'a>(
    felder: &'a [(String, Wert)],
    name: &str,
    befund: &mut Befund,
) -> Option<&'a Wert> {
    let wert = feld(felder, name);
    if wert.is_none() {
        befund.melde(Fehler::SchluesselFehlt);
    }
    wert
}

/// A required key with a text value.
pub(crate) fn text<'a>(
    felder: &'a [(String, Wert)],
    name: &str,
    befund: &mut Befund,
) -> Option<&'a str> {
    let Wert::Text(t) = pflicht(felder, name, befund)? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    Some(t)
}

/// A required key with a text value of the form of a key.
pub(crate) fn kennung<'a>(
    felder: &'a [(String, Wert)],
    name: &str,
    befund: &mut Befund,
) -> Option<&'a str> {
    let t = text(felder, name, befund)?;
    kennung_pruefen(t, befund);
    Some(t)
}

fn kennung_pruefen(t: &str, befund: &mut Befund) {
    if !ist_kennung(t) {
        befund.melde(Fehler::KennungForm);
    }
}

pub(crate) fn anzahl(anzahl: usize, von: usize, bis: usize, befund: &mut Befund) {
    if !(von..=bis).contains(&anzahl) {
        befund.melde(Fehler::Anzahl);
    }
}

/// Records stage 10 when a value occurs twice.
pub(crate) fn ohne_doppel<T: Eq + Hash>(werte: impl Iterator<Item = T>, befund: &mut Befund) {
    let mut gesehen = HashSet::new();
    if werte.into_iter().any(|wert| !gesehen.insert(wert)) {
        befund.melde(Fehler::KennungDoppelt);
    }
}

/// The elements of a list of keys. A non-text element records stage 6, a text of the wrong form stage 9.
pub(crate) fn kennungen(elemente: &[Wert], befund: &mut Befund) -> Vec<String> {
    let mut namen = Vec::new();
    for element in elemente {
        match element {
            Wert::Text(t) => {
                kennung_pruefen(t, befund);
                namen.push(t.clone());
            }
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    namen
}

/// Whether `fassung` is a JSON number with the value `soll`: the integer `soll`, or a number with fraction or exponent
/// that has the same value (`3.0`).
fn fassung_ist(felder: &[(String, Wert)], soll: u8) -> bool {
    match feld(felder, "fassung") {
        Some(Wert::Ganzzahl(zahl)) => *zahl == soll.to_string(),
        Some(Wert::Kommazahl(zahl)) => zahl
            .parse::<f64>()
            .is_ok_and(|wert| wert.to_bits() == f64::from(soll).to_bits()),
        _ => false,
    }
}

/// The version that stages 3 and 5 use: the form of version 3 when `fassung` is a JSON number with the value 3 (also
/// `3.0`), the form of version 2 at the value 2, otherwise the form of version 1.
fn bezugsfassung(felder: &[(String, Wert)]) -> u8 {
    if fassung_ist(felder, 3) {
        3
    } else if fassung_ist(felder, 2) {
        2
    } else {
        1
    }
}

fn fassung(felder: &[(String, Wert)], befund: &mut Befund) {
    match pflicht(felder, "fassung", befund) {
        None => {}
        Some(Wert::Ganzzahl(zahl)) if matches!(zahl.as_str(), "1" | "2" | "3") => {}
        Some(Wert::Ganzzahl(_)) => befund.melde(Fehler::FassungUnbekannt),
        Some(_) => befund.melde(Fehler::TypFalsch),
    }
}

fn klassen(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<String> {
    let Some(wert) = pflicht(felder, "klassen", befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 1, 16, befund);
    let namen = kennungen(elemente, befund);
    ohne_doppel(namen.iter(), befund);
    namen
}

fn vorgabestufe(felder: &[(String, Wert)], befund: &mut Befund) -> Option<String> {
    let Wert::Text(t) = feld(felder, "vorgabestufe")? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    kennung_pruefen(t, befund);
    Some(t.clone())
}

fn routen(felder: &[(String, Wert)], bezug: u8, befund: &mut Befund) -> Vec<Route> {
    let Some(wert) = pflicht(felder, "routen", befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 1, 64, befund);
    let mut routen = Vec::new();
    for element in elemente {
        match element {
            Wert::Objekt(felder) => routen.push(route(felder, bezug, befund)),
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(routen.iter().map(|route| &route.schluessel), befund);
    routen
}

fn route(felder: &[(String, Wert)], bezug: u8, befund: &mut Befund) -> Route {
    let erlaubt: &[&str] = match bezug {
        3 => &ROUTE_3,
        2 => &ROUTE_2,
        _ => &ROUTE,
    };
    unbekannte(felder, erlaubt, befund);
    let klasse = match feld(felder, "klasse") {
        None | Some(Wert::Null) => {
            befund.melde(Fehler::RouteOhneKlasse);
            String::new()
        }
        Some(Wert::Text(t)) => {
            kennung_pruefen(t, befund);
            t.clone()
        }
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            String::new()
        }
    };
    let schluessel = kennung(felder, "schluessel", befund)
        .unwrap_or_default()
        .to_owned();
    let art = art(felder, befund).unwrap_or(Routenart::Cloud);
    let mut route = Route {
        schluessel,
        art,
        klasse,
        rang: 0,
        ziel: None,
        modell: None,
        netzziele: Vec::new(),
        eingeschraenktes_token: false,
        ziel_oeffentlich: false,
        protokoll_pfad_voll: false,
    };
    if bezug >= 2 {
        ziel_und_netz(felder, &mut route, befund);
    }
    if bezug == 3 {
        fassung3::ziel_oeffentlich(felder, &mut route, befund);
        route.protokoll_pfad_voll = fassung3::protokoll_pfad_voll(felder, befund);
    }
    route
}

/// Version 2 of a route: `ziel`, `modell` and `netzziele` with stages 18 to 31.
fn ziel_und_netz(felder: &[(String, Wert)], route: &mut Route, befund: &mut Befund) {
    let ziel = netz::ziel(felder, befund);
    route.modell = netz::modell(felder, befund);
    route.netzziele = netz::netzziele(felder, befund);
    route.ziel = ziel;
    match route.art {
        Routenart::Lokal => {
            // stage 18: a local route needs `ziel`; without `modell` the model comes from the start (contract 2, decision
            // of 30.11.2026; alt: `ziel` and `modell`)
            if feld(felder, "ziel").is_none() {
                befund.melde(Fehler::ZielArt);
            }
            if !route.netzziele.is_empty() {
                befund.melde(Fehler::NetzzielLokal);
            }
        }
        Routenart::Cloud => {
            if feld(felder, "ziel").is_some() {
                befund.melde(Fehler::ZielArt);
            }
        }
    }
    netz::schluesselregeln(&route.netzziele, befund);
    eingeschraenktes_token(felder, route, befund);
}

/// The admin switch `eingeschraenktes_token` of a route of version 2 (addendum Business): absent means off. A value that is
/// no boolean is stage 6; `true` at a route without a target with `schluessel: true` is stage 37, because the switch would
/// reach no target.
fn eingeschraenktes_token(felder: &[(String, Wert)], route: &mut Route, befund: &mut Befund) {
    match feld(felder, "eingeschraenktes_token") {
        None => {}
        Some(Wert::Bool(b)) => route.eingeschraenktes_token = *b,
        Some(_) => befund.melde(Fehler::TypFalsch),
    }
    if route.eingeschraenktes_token
        && !route
            .netzziele
            .iter()
            .any(|z| z.zugriff() == Zugriff::KopfEinsetzen && z.schluessel())
    {
        befund.melde(Fehler::TokenOhneSchluessel);
    }
}

fn art(felder: &[(String, Wert)], befund: &mut Befund) -> Option<Routenart> {
    match pflicht(felder, "art", befund)? {
        Wert::Text(t) if t == "cloud" => Some(Routenart::Cloud),
        Wert::Text(t) if t == "lokal" => Some(Routenart::Lokal),
        Wert::Text(_) => {
            befund.melde(Fehler::ArtUnbekannt);
            None
        }
        _ => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

fn kunden(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Kunde> {
    let Some(wert) = pflicht(felder, "kunden", befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, 256, befund);
    let mut kunden = Vec::new();
    for element in elemente {
        match element {
            Wert::Objekt(felder) => kunden.push(kunde(felder, befund)),
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(kunden.iter().map(|kunde| &kunde.schluessel), befund);
    kunden
}

fn kunde(felder: &[(String, Wert)], befund: &mut Befund) -> Kunde {
    unbekannte(felder, &KUNDE, befund);
    let schluessel = kennung(felder, "schluessel", befund)
        .unwrap_or_default()
        .to_owned();
    let erlaubt = routenliste(felder, "erlaubt", befund);
    let verboten = routenliste(felder, "verboten", befund);
    Kunde {
        schluessel,
        erlaubt,
        verboten,
    }
}

/// An optional list of route keys, at most 64 entries, without duplicates.
fn routenliste(felder: &[(String, Wert)], name: &str, befund: &mut Befund) -> Vec<String> {
    let Some(wert) = feld(felder, name) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, 64, befund);
    let namen = kennungen(elemente, befund);
    ohne_doppel(namen.iter(), befund);
    namen
}

/// The object `kundendaten_an_cloud`: required in every version, with `vorgabe` and `freigaben`.
fn kundendaten(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Freigabe> {
    let Some(wert) = pflicht(felder, "kundendaten_an_cloud", befund) else {
        return Vec::new();
    };
    let Wert::Objekt(objekt) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    unbekannte(objekt, &KUNDENDATEN, befund);
    vorgabe(objekt, befund);
    let Some(wert) = pflicht(objekt, "freigaben", befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, 1024, befund);
    let mut freigaben = Vec::new();
    for element in elemente {
        match element {
            Wert::Objekt(felder) => freigaben.push(freigabe(felder, befund)),
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(
        freigaben
            .iter()
            .map(|freigabe| (&freigabe.route, &freigabe.kunde)),
        befund,
    );
    freigaben
}

fn vorgabe(objekt: &[(String, Wert)], befund: &mut Befund) {
    match pflicht(objekt, "vorgabe", befund) {
        None => {}
        Some(Wert::Text(t)) if t == "nie" => {}
        Some(Wert::Text(_)) => befund.melde(Fehler::VorgabeWert),
        Some(_) => befund.melde(Fehler::TypFalsch),
    }
}

fn freigabe(felder: &[(String, Wert)], befund: &mut Befund) -> Freigabe {
    unbekannte(felder, &FREIGABE, befund);
    let route = kennung(felder, "route", befund)
        .unwrap_or_default()
        .to_owned();
    let kunde = kennung(felder, "kunde", befund)
        .unwrap_or_default()
        .to_owned();
    Freigabe { route, kunde }
}

/// The optional block `harness` of version 2: the tool kinds that the Copilot CLI runs without asking. A value
/// that is a text but none of the three allowed kinds records stage 34. An invalid file keeps nothing.
fn harness(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<Werkzeug> {
    let Some(wert) = feld(felder, "harness") else {
        return Vec::new();
    };
    let Wert::Objekt(eintraege) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    unbekannte(eintraege, &HARNESS, befund);
    let Some(copilot) = feld(eintraege, "copilot") else {
        return Vec::new();
    };
    let Wert::Objekt(copilot) = copilot else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    unbekannte(copilot, &HARNESS_COPILOT, befund);
    let Some(liste) = pflicht(copilot, "werkzeuge_ohne_rueckfrage", befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = liste else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    let mut werte = Vec::new();
    let mut gueltig = Vec::new();
    for element in elemente {
        match element {
            Wert::Text(t) => {
                werte.push(t.as_str());
                match Werkzeug::aus_wert(t) {
                    Some(werkzeug) => gueltig.push(werkzeug),
                    None => befund.melde(Fehler::WerkzeugWert),
                }
            }
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(werte.into_iter(), befund);
    gueltig
}

/// The optional block `mcp` of version 2: the form is checked, the servers are kept in the order of the file.
fn mcp(felder: &[(String, Wert)], befund: &mut Befund) -> Vec<McpServer> {
    let Some(wert) = feld(felder, "mcp") else {
        return Vec::new();
    };
    let Wert::Objekt(server) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(server.len(), 0, 64, befund);
    let mut gelesen = Vec::new();
    for (name, wert) in server {
        kennung_pruefen(name, befund);
        match wert {
            Wert::Objekt(felder) => gelesen.push(mcp_server(name, felder, befund)),
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    gelesen
}

fn mcp_server(name: &str, felder: &[(String, Wert)], befund: &mut Befund) -> McpServer {
    unbekannte(felder, &MCP_SERVER, befund);
    let lesen = werkzeuge(felder, "lesen", befund);
    let schreiben = werkzeuge(felder, "schreiben", befund);
    let umkehrbar = if feld(felder, "umkehrbar").is_some() {
        werkzeuge(felder, "umkehrbar", befund)
    } else {
        Vec::new()
    };
    let review_by = match feld(felder, "review_by") {
        None => None,
        Some(Wert::Text(text)) => {
            let ende = folgetag_ms(text);
            if ende.is_none() {
                befund.melde(Fehler::DatumForm);
            }
            ende.map(|ms| (text.clone(), ms))
        }
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    };
    let mut inventar_freigegeben = false;
    if let Some(wert) = feld(felder, "inventar_freigegeben") {
        match wert {
            Wert::Bool(b) => inventar_freigegeben = *b,
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    let mut freigabe = true;
    if let Some(wert) = feld(felder, "freigabe") {
        match wert {
            Wert::Bool(b) => freigabe = *b,
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    let frist_ms = frist(felder, "frist_ms", befund).unwrap_or(MCP_FRIST_VORGABE_MS);
    let einloesefrist_ms =
        frist(felder, "einloesefrist_ms", befund).unwrap_or(MCP_EINLOESEFRIST_VORGABE_MS);
    // A name stands in at most one of the three lists.
    if lesen
        .iter()
        .any(|name| schreiben.contains(name) || umkehrbar.contains(name))
        || schreiben.iter().any(|name| umkehrbar.contains(name))
    {
        befund.melde(Fehler::McpDoppelt);
    }
    McpServer {
        name: name.to_owned(),
        lesen,
        schreiben,
        umkehrbar,
        freigabe,
        frist_ms,
        einloesefrist_ms,
        review_by,
        inventar_freigegeben,
    }
}

/// `review_by` of a server: a calendar day `JJJJ-MM-TT` from the year 1970 on. The value is the start of the following
/// day in milliseconds since 1970-01-01 00:00:00 UTC (from then on the server is locked); `None` for any other text.
pub(crate) fn folgetag_ms(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let zahl = |von: usize, bis: usize| -> Option<u64> {
        b[von..bis].iter().try_fold(0_u64, |summe, z| {
            z.is_ascii_digit().then(|| summe * 10 + u64::from(z - b'0'))
        })
    };
    let (jahr, monat, tag) = (zahl(0, 4)?, zahl(5, 7)?, zahl(8, 10)?);
    let schalt = (jahr % 4 == 0 && jahr % 100 != 0) || jahr % 400 == 0;
    let laenge = match monat {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if schalt => 29,
        2 => 28,
        _ => return None,
    };
    if jahr < 1970 || tag == 0 || tag > laenge {
        return None;
    }
    // Days from 1970-01-01 to the given day (civil calendar, March-based year).
    let (j, m) = if monat <= 2 {
        (jahr - 1, monat + 9)
    } else {
        (jahr, monat - 3)
    };
    let tage = 365 * j + j / 4 - j / 100 + j / 400 + (153 * m + 2) / 5 + tag - 1 - 719_468;
    Some((tage + 1) * 86_400_000)
}

/// An optional deadline: an integer from 1 to 86400000. `None` when absent or violating the form.
fn frist(felder: &[(String, Wert)], name: &str, befund: &mut Befund) -> Option<u64> {
    match feld(felder, name) {
        None => None,
        Some(Wert::Ganzzahl(zahl)) => {
            let im_bereich = zahl
                .parse::<i128>()
                .ok()
                .filter(|wert| (1..=FRIST_MAX).contains(wert))
                .and_then(|wert| u64::try_from(wert).ok());
            if im_bereich.is_none() {
                befund.melde(Fehler::FristBereich);
            }
            im_bereich
        }
        Some(_) => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

/// A required list of tool names, at most 256, without duplicates.
fn werkzeuge(felder: &[(String, Wert)], name: &str, befund: &mut Befund) -> Vec<String> {
    let Some(wert) = pflicht(felder, name, befund) else {
        return Vec::new();
    };
    let Wert::Liste(elemente) = wert else {
        befund.melde(Fehler::TypFalsch);
        return Vec::new();
    };
    anzahl(elemente.len(), 0, 256, befund);
    let mut namen = Vec::new();
    for element in elemente {
        match element {
            Wert::Text(t) => {
                if !ist_werkzeug(t) {
                    befund.melde(Fehler::KennungForm);
                }
                namen.push(t.clone());
            }
            _ => befund.melde(Fehler::TypFalsch),
        }
    }
    ohne_doppel(namen.iter(), befund);
    namen
}

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`
fn ist_werkzeug(text: &str) -> bool {
    let mut zeichen = text.bytes();
    let erstes = zeichen.next().is_some_and(|b| b.is_ascii_alphanumeric());
    erstes
        && text.len() <= 128
        && zeichen.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}
