//! The route state and the zones of the start (contract `dienst`, Nachtrag "Routenlage (A46, A129)"): the status of each route, the
//! zones with their name, prefix and rule, and the class of each project. The service reads them from the file `lauf.routenlage`.
//! It is the interim source until the loader of the rule levels (`routen_status` of the Firmenvorgabe, contract `regelebenen`) and
//! the model zones of contract 2 deliver them; the form is the part of both that the start needs.
//!
//! From it come the four fields per route of `Startwahl` version 3 and the check of a run before its child: a route that is not
//! `frei` or has no entry is refused for everyone (A46), a project that is not the one of the working folder is refused, and with
//! zones a route without a zone and a zone that may not see the class of the session (the class of its project, A32; with a customer
//! the highest class) are refused (A129). The refusal names zone, class and rule. Everything is checked before anything of the
//! session is made, so a refused run sends nothing to a model, and again right before a start that waited goes on.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::starten::Abgelehnt;

/// The largest file `lauf.routenlage` in bytes, the bound of the settings file.
pub(crate) const LAGE_MAX: u64 = 65_536;
/// The most entries of `routen_status` and of `zonen` (contract `regelebenen`: `routen_status` 0 to 64).
const LISTE_MAX: usize = 64;
/// The most entries of `projekte`.
const PROJEKTE_MAX: usize = 256;
/// The longest `ordner` of a project in characters.
const ORDNER_MAX: usize = 4096;
/// The reason of a route without an entry in `routen_status`.
const OHNE_EINTRAG: &str = "kein Eintrag in der Routenlage";

/// The status of a route (contract `regelebenen`, `routen_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// Open.
    Frei,
    /// Blocked for everyone.
    Gesperrt,
    /// In evaluation; blocked for everyone like `gesperrt`.
    Evaluierung,
}

impl Status {
    fn kennung(self) -> &'static str {
        match self {
            Status::Frei => "frei",
            Status::Gesperrt => "gesperrt",
            Status::Evaluierung => "evaluierung",
        }
    }
}

/// The classes a zone admits, by position in `klassen` of the settings (contract `datentor zonen`, section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Klassensatz {
    /// Up to the highest class.
    Alle,
    /// Only the first class.
    Niedrigste,
    /// No class.
    Keine,
}

/// A zone of the admins with its display data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Zone {
    pub(crate) name: String,
    pub(crate) praefix: String,
    klassen: Klassensatz,
    regel: String,
    routen: Vec<String>,
}

impl Zone {
    /// The zone as the list and `Startwahl` carry it: `{"name", "praefix"}`.
    pub(crate) fn anzeige(&self) -> Value {
        json!({"name": self.name, "praefix": self.praefix})
    }

    /// „Zone Z4 [PUBLIC]“, the words of the view (`ansicht::routen::Zone::text`).
    fn text(&self) -> String {
        format!("Zone {} [{}]", self.name, self.praefix)
    }
}

/// A project with the class of its data and its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Projekt {
    schluessel: String,
    klasse: String,
    ordner: PathBuf,
}

/// The parts of a start that the check reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lauf<'a> {
    pub(crate) route: &'a str,
    pub(crate) projekt: Option<&'a str>,
    pub(crate) kunde: Option<&'a str>,
    pub(crate) arbeitsordner: &'a str,
}

/// The checked content of `lauf.routenlage`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lage {
    status: Vec<(String, Status, String)>,
    zonen: Vec<Zone>,
    projekte: Vec<Projekt>,
}

/// `^[a-z0-9][a-z0-9._-]{0,63}$`, the key form of contract 3.
fn ist_schluessel(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=64).contains(&b.len())
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// A text in the key form: the key of a route as the settings have it, so an entry with another spelling is a violation of the form.
fn schluesseltext(v: Option<&Value>) -> Option<String> {
    v?.as_str().filter(|s| ist_schluessel(s)).map(str::to_owned)
}

/// A text of 1 to `max` characters without control characters (U+0000 to U+001F, U+007F).
fn text(v: Option<&Value>, max: usize) -> Option<String> {
    let t = v?.as_str()?;
    let n = t.chars().count();
    ((1..=max).contains(&n) && !t.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}'))
        .then(|| t.to_owned())
}

/// An object with only keys of `erlaubt` and every key of `pflicht`.
fn objekt<'a>(v: &'a Value, erlaubt: &[&str], pflicht: &[&str]) -> Option<&'a Map<String, Value>> {
    let o = v.as_object()?;
    (o.keys().all(|k| erlaubt.contains(&k.as_str())) && pflicht.iter().all(|k| o.contains_key(*k)))
        .then_some(o)
}

/// A list of at most `max` entries; a missing key is the empty list.
fn liste<'a>(o: &'a Map<String, Value>, k: &str, max: usize) -> Option<&'a [Value]> {
    match o.get(k) {
        None => Some(&[]),
        Some(Value::Array(a)) if a.len() <= max => Some(a),
        Some(_) => None,
    }
}

impl Lage {
    /// Reads the file `pfad`: a regular file of at most [`LAGE_MAX`] bytes in the closed form of the contract. `None` for every
    /// other file; the service then refuses every start (`routenlage_unlesbar`) and offers no route.
    pub(crate) fn laden(pfad: &str) -> Option<Lage> {
        if !std::fs::metadata(pfad).ok()?.is_file() {
            return None;
        }
        let mut roh = Vec::new();
        File::open(pfad)
            .ok()?
            .take(LAGE_MAX + 1)
            .read_to_end(&mut roh)
            .ok()?;
        if u64::try_from(roh.len()).ok()? > LAGE_MAX {
            return None;
        }
        Lage::lesen(&serde_json::from_slice(&roh).ok()?)
    }

    /// The content of the file, checked; `None` at the first violation (fail closed).
    pub(crate) fn lesen(v: &Value) -> Option<Lage> {
        let o = objekt(
            v,
            &["fassung", "routen_status", "zonen", "projekte"],
            &["fassung"],
        )?;
        if o.get("fassung") != Some(&json!(1)) {
            return None;
        }
        let mut lage = Lage::default();
        for e in liste(o, "routen_status", LISTE_MAX)? {
            let e = objekt(
                e,
                &["route", "status", "grund"],
                &["route", "status", "grund"],
            )?;
            let route = schluesseltext(e.get("route"))?;
            let status = match e.get("status").and_then(Value::as_str)? {
                "frei" => Status::Frei,
                "gesperrt" => Status::Gesperrt,
                "evaluierung" => Status::Evaluierung,
                _ => return None,
            };
            let grund = text(e.get("grund"), 200)?;
            if lage.status.iter().any(|(r, ..)| *r == route) {
                return None;
            }
            lage.status.push((route, status, grund));
        }
        let mut zonenschluessel: Vec<&str> = Vec::new();
        for z in liste(o, "zonen", LISTE_MAX)? {
            let felder = [
                "schluessel",
                "name",
                "praefix",
                "klassen",
                "regel",
                "routen",
            ];
            let z = objekt(z, &felder, &felder)?;
            let schluessel = z.get("schluessel").and_then(Value::as_str)?;
            let klassen = match z.get("klassen").and_then(Value::as_str)? {
                "alle" => Klassensatz::Alle,
                "niedrigste" => Klassensatz::Niedrigste,
                "keine" => Klassensatz::Keine,
                _ => return None,
            };
            let routen = z
                .get("routen")
                .and_then(Value::as_array)
                .filter(|a| a.len() <= LISTE_MAX)?
                .iter()
                .map(|r| schluesseltext(Some(r)))
                .collect::<Option<Vec<String>>>()?;
            // a zone key once, a route in at most one zone and once in it (contract `datentor zonen`, section 3)
            let belegt = |r: &String| {
                lage.zonen.iter().any(|x| x.routen.contains(r))
                    || routen.iter().filter(|x| *x == r).count() > 1
            };
            if !ist_schluessel(schluessel)
                || zonenschluessel.contains(&schluessel)
                || routen.iter().any(belegt)
            {
                return None;
            }
            zonenschluessel.push(schluessel);
            let zone = Zone {
                name: text(z.get("name"), 32)?,
                praefix: text(z.get("praefix"), 32)?,
                klassen,
                regel: text(z.get("regel"), 64)?,
                routen,
            };
            if lage.zonen.iter().any(|x| x.name == zone.name) {
                return None;
            }
            lage.zonen.push(zone);
        }
        for p in liste(o, "projekte", PROJEKTE_MAX)? {
            let felder = ["schluessel", "klasse", "ordner"];
            let p = objekt(p, &felder, &felder)?;
            let projekt = Projekt {
                schluessel: schluesseltext(p.get("schluessel"))?,
                klasse: text(p.get("klasse"), 64)?,
                ordner: PathBuf::from(text(p.get("ordner"), ORDNER_MAX)?),
            };
            let doppelt =
                |x: &Projekt| x.schluessel == projekt.schluessel || x.ordner == projekt.ordner;
            if !projekt.ordner.is_absolute() || lage.projekte.iter().any(doppelt) {
                return None;
            }
            lage.projekte.push(projekt);
        }
        Some(lage)
    }

    /// Whether the option of the model zones is on: the file names at least one zone. Then a route without a zone is blocked.
    fn mit_zonen(&self) -> bool {
        !self.zonen.is_empty()
    }

    /// The zone of route `route`.
    pub(crate) fn zone(&self, route: &str) -> Option<&Zone> {
        self.zonen
            .iter()
            .find(|z| z.routen.iter().any(|r| r == route))
    }

    /// Status and reason of route `route`; a route without an entry is `gesperrt` (fail closed: a block under a wrong name never
    /// leaves the route it means open).
    fn status(&self, route: &str) -> (Status, &str) {
        self.status
            .iter()
            .find(|(r, ..)| r == route)
            .map_or((Status::Gesperrt, OHNE_EINTRAG), |(_, s, g)| {
                (*s, g.as_str())
            })
    }

    /// The routes of the file, in `routen_status` or in a zone, that the settings do not have, each once.
    fn fremde(&self, einst: &einstellungen::Einstellungen) -> Vec<String> {
        let mut fremd: Vec<String> = Vec::new();
        let status = self.status.iter().map(|(r, ..)| r);
        for r in status.chain(self.zonen.iter().flat_map(|z| &z.routen)) {
            if einst.route(r).is_none() && !fremd.contains(r) {
                fremd.push(r.clone());
            }
        }
        fremd
    }

    /// The project whose folder holds the working folder, both measured (links resolved); of nested projects the innermost. Refused
    /// (`projekt_ordner`) are a working folder that cannot be measured, one that two projects hold equally, and a named project of
    /// the file that is not the project of the folder, or any other name in the folder of a project.
    fn projekt_pruefen(&self, lauf: &Lauf) -> Result<Option<&Projekt>, Abgelehnt> {
        if self.projekte.is_empty() {
            return Ok(None);
        }
        let Ok(echt) = std::fs::canonicalize(lauf.arbeitsordner) else {
            return Err(abgelehnt(
                "projekt_ordner",
                "Projekt des Arbeitsordners nicht messbar".to_owned(),
            ));
        };
        let mut besitzer: Vec<&Projekt> = Vec::new();
        let mut tiefe = 0;
        for p in &self.projekte {
            let ordner = std::fs::canonicalize(&p.ordner).unwrap_or_else(|_| p.ordner.clone());
            let t = Path::components(&ordner).count();
            if !echt.starts_with(&ordner) || t < tiefe {
                continue;
            }
            if t > tiefe {
                besitzer.clear();
            }
            tiefe = t;
            besitzer.push(p);
        }
        let genannt = |p: &Projekt| lauf.projekt.is_none_or(|n| n == p.schluessel);
        let bekannt = |n: &str| self.projekte.iter().any(|p| p.schluessel == n);
        match besitzer.as_slice() {
            [] if !lauf.projekt.is_some_and(bekannt) => Ok(None),
            [p] if genannt(p) => Ok(Some(p)),
            [_, _, ..] => Err(abgelehnt(
                "projekt_ordner",
                "Arbeitsordner gehört zu mehreren Projekten".to_owned(),
            )),
            _ => Err(abgelehnt(
                "projekt_ordner",
                format!(
                    "Projekt {} passt nicht zum Arbeitsordner",
                    lauf.projekt.unwrap_or_default()
                ),
            )),
        }
    }

    /// The class of the session. With a customer the highest class, as in stage 16a; a project never lowers it. Else the class of the
    /// named project (`besitzer`, checked against the working folder), else `vorgabestufe`, the class of unclassified data. A
    /// session in the folder of a project that it does not name gets the higher one of both, so leaving the name out opens nothing.
    fn klasse<'a>(
        lauf: &Lauf,
        besitzer: Option<&'a Projekt>,
        einst: &'a einstellungen::Einstellungen,
    ) -> &'a str {
        let vorgabe = einst.vorgabestufe();
        if lauf.kunde.is_some() {
            return einst.klassen().last().map_or(vorgabe, String::as_str);
        }
        let Some(p) = besitzer else {
            return vorgabe;
        };
        let rang = |k: &str| einst.klassen().iter().position(|x| x == k);
        // a class the settings do not know has no rank and stays: no zone admits it
        let hoeher = rang(&p.klasse).is_none_or(|r| r >= einst.vorgabestufe_rang());
        if lauf.projekt.is_some() || hoeher {
            &p.klasse
        } else {
            vorgabe
        }
    }

    /// The fields of version 3 of route `route` in `Startwahl`: `status`, `grund` (`null` for an open route), `zone`
    /// (`{name, praefix}` or `null`) and `waehlbar`. A route is waehlbar when it is `frei` and, with zones, has a zone that admits a
    /// class; else `grund` says why.
    pub(crate) fn felder(&self, route: &str) -> Map<String, Value> {
        let (status, grund) = self.status(route);
        let zone = self.zone(route);
        let zonengrund = match zone {
            None if self.mit_zonen() => Some("Route hat keine Zone".to_owned()),
            Some(z) if z.klassen == Klassensatz::Keine => Some(format!("Regel: {}", z.regel)),
            _ => None,
        };
        let waehlbar = status == Status::Frei && zonengrund.is_none();
        let grund = match status {
            Status::Frei => zonengrund.unwrap_or_else(|| grund.to_owned()),
            _ => grund.to_owned(),
        };
        let mut m = Map::new();
        m.insert("status".into(), json!(status.kennung()));
        m.insert(
            "grund".into(),
            if waehlbar { Value::Null } else { json!(grund) },
        );
        m.insert("zone".into(), zone.map_or(Value::Null, Zone::anzeige));
        m.insert("waehlbar".into(), json!(waehlbar));
        m
    }

    /// The check of the run `lauf` (A46, A129), before anything of the session is made. The first violation answers: a route that is
    /// not `frei` or has no entry (`route_gesperrt`), a project that is not the one of the working folder (`projekt_ordner`), with
    /// zones a route without a zone (`zone_fehlt`), and a zone that may not see the class of the session (`zone_klasse`, the class of
    /// [`Lage::klasse`]). `Ok` carries the zone of the route for the list.
    pub(crate) fn pruefen(
        &self,
        lauf: &Lauf,
        einst: &einstellungen::Einstellungen,
    ) -> Result<Option<&Zone>, Abgelehnt> {
        let route = lauf.route;
        let (status, grund) = self.status(route);
        match status {
            Status::Frei => {}
            Status::Gesperrt => {
                return Err(abgelehnt(
                    "route_gesperrt",
                    format!("Route {route} ist gesperrt: {grund}"),
                ));
            }
            Status::Evaluierung => {
                return Err(abgelehnt(
                    "route_gesperrt",
                    format!("Route {route} ist in Evaluierung: {grund}"),
                ));
            }
        }
        let besitzer = self.projekt_pruefen(lauf)?;
        let Some(zone) = self.zone(route) else {
            if self.mit_zonen() {
                return Err(abgelehnt(
                    "zone_fehlt",
                    format!("Route {route} hat keine Zone"),
                ));
            }
            return Ok(None);
        };
        let klasse = Self::klasse(lauf, besitzer, einst);
        let rang = einst.klassen().iter().position(|k| k == klasse);
        let grenze = match zone.klassen {
            Klassensatz::Alle => einst.klassen().len().checked_sub(1),
            Klassensatz::Niedrigste => Some(0),
            Klassensatz::Keine => None,
        };
        match (rang, grenze) {
            (Some(r), Some(g)) if r <= g => Ok(Some(zone)),
            _ => Err(abgelehnt(
                "zone_klasse",
                format!(
                    "{} darf die Klasse {klasse} nicht sehen, Regel: {}",
                    zone.text(),
                    zone.regel
                ),
            )),
        }
    }
}

/// The route state as the service has it at a `Startwahl` or a `Starten`: without the key `lauf.routenlage`, read, or not readable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Quelle {
    /// No key `lauf.routenlage`: every route is open and has no zone, and `Startwahl` stays as before, byte for byte.
    Ohne,
    /// The file, checked.
    Gelesen(Lage),
    /// The file cannot be read or breaks the form: no route is offered and every start is refused (fail closed).
    Unlesbar,
}

impl Quelle {
    /// Reads `pfad` (`lauf.routenlage`), once per `Startwahl` and per `Starten`.
    pub(crate) fn laden(pfad: Option<&str>) -> Quelle {
        match pfad {
            None => Quelle::Ohne,
            Some(p) => Lage::laden(p).map_or(Quelle::Unlesbar, Quelle::Gelesen),
        }
    }

    /// `Startwahl` with the route state: without the key unchanged; else version 3, and every route with a key carries the four
    /// fields of [`Lage::felder`]. When the file cannot be read every route is `gesperrt` with the reason „Routenlage nicht
    /// lesbar“ and not waehlbar.
    pub(crate) fn startwahl(&self, mut inhalt: Value) -> Value {
        if *self == Quelle::Ohne {
            return inhalt;
        }
        inhalt["fassung"] = json!(3);
        if let Some(routen) = inhalt.get_mut("routen").and_then(Value::as_array_mut) {
            for r in routen.iter_mut() {
                let Some(schluessel) = r
                    .get("schluessel")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                else {
                    continue;
                };
                let felder = match self {
                    Quelle::Gelesen(l) => l.felder(&schluessel),
                    _ => json!({"status": "gesperrt", "grund": "Routenlage nicht lesbar", "zone": null,
                                "waehlbar": false})
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                };
                if let Some(o) = r.as_object_mut() {
                    o.extend(felder);
                }
            }
        }
        inhalt
    }

    /// The routes of the file that the settings do not have (see [`Lage::fremde`]); none without the file or with an unreadable one.
    pub(crate) fn fremde(&self, einst: &einstellungen::Einstellungen) -> Vec<String> {
        match self {
            Quelle::Gelesen(l) => l.fremde(einst),
            _ => Vec::new(),
        }
    }

    /// The zone of route `route` for the list (`{name, praefix}`); `None` without the file, with an unreadable one or without a zone.
    pub(crate) fn zone_anzeige(&self, route: &str) -> Option<Value> {
        match self {
            Quelle::Gelesen(l) => l.zone(route).map(Zone::anzeige),
            _ => None,
        }
    }

    /// The check of a run before its child ([`Lage::pruefen`]): without the key nothing is checked; an unreadable file refuses every
    /// start (`routenlage_unlesbar`). `Ok` carries the zone of the route for the list (`{name, praefix}`), if it has one.
    pub(crate) fn pruefen(
        &self,
        lauf: &Lauf,
        einst: &einstellungen::Einstellungen,
    ) -> Result<Option<Value>, Abgelehnt> {
        match self {
            Quelle::Ohne => Ok(None),
            Quelle::Unlesbar => Err(Abgelehnt::fest("routenlage_unlesbar")),
            Quelle::Gelesen(l) => l.pruefen(lauf, einst).map(|z| z.map(Zone::anzeige)),
        }
    }
}

/// A refusal of the route state: `grund` and `code` are the same word, the text names route, zone, class and rule.
fn abgelehnt(code: &str, text: String) -> Abgelehnt {
    Abgelehnt {
        grund: code.to_owned(),
        code: code.to_owned(),
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings of the cases: the classes `oeffentlich`, `intern`, `kundendaten`; `vorgabestufe` `kundendaten`; routes `rl`, `rp`,
    /// `r2`, `rx`.
    fn einst() -> einstellungen::Einstellungen {
        einstellungen::lesen(
            br#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten",
            "routen":[{"schluessel":"rl","art":"lokal","klasse":"kundendaten"},
                      {"schluessel":"rp","art":"cloud","klasse":"intern"},
                      {"schluessel":"r2","art":"cloud","klasse":"intern"},
                      {"schluessel":"rx","art":"cloud","klasse":"intern"}],
            "kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
        )
        .expect("Einstellungen")
    }

    /// The case of A129: zones LOCAL (all classes) and PUBLIC (rule „nur öffentliche“), project `q` with `kundendaten`, project
    /// `o` with `oeffentlich`; A46: route `r2` blocked with a reason.
    fn lage() -> Lage {
        Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "r2", "status": "gesperrt", "grund": "Vertrag in Prüfung"},
                              {"route": "rl", "status": "frei", "grund": "geprüft"},
                              {"route": "rp", "status": "frei", "grund": "geprüft"},
                              {"route": "rx", "status": "frei", "grund": "geprüft"}],
            "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "LOCAL", "klassen": "alle", "regel": "alle Klassen",
                       "routen": ["rl"]},
                      {"schluessel": "z4", "name": "Z4", "praefix": "PUBLIC", "klassen": "niedrigste",
                       "regel": "nur öffentliche", "routen": ["rp", "r2"]}],
            "projekte": [{"schluessel": "q", "klasse": "kundendaten", "ordner": ordner("q")},
                         {"schluessel": "o", "klasse": "oeffentlich", "ordner": ordner("o")}]}))
        .expect("Lage")
    }

    /// The folders of the projects: real folders of this crate, so nothing is made and nothing stays. `q` is `src`, `o` is `tests`,
    /// every other name is the folder of the crate, which belongs to no project.
    fn ordner(projekt: &str) -> &'static str {
        match projekt {
            "q" => concat!(env!("CARGO_MANIFEST_DIR"), "/src"),
            "o" => concat!(env!("CARGO_MANIFEST_DIR"), "/tests"),
            _ => env!("CARGO_MANIFEST_DIR"),
        }
    }

    /// A run over `route` for `projekt` in its folder, without a customer.
    fn lauf<'a>(route: &'a str, projekt: Option<&'a str>) -> Lauf<'a> {
        Lauf {
            route,
            projekt,
            kunde: None,
            arbeitsordner: ordner(projekt.unwrap_or_default()),
        }
    }

    fn code(r: Result<Option<&Zone>, Abgelehnt>) -> Result<Option<String>, (String, String)> {
        r.map(|z| z.map(|z| z.praefix.clone()))
            .map_err(|a| (a.code, a.text))
    }

    /// A46: a blocked route is refused with its reason, for every project.
    #[test]
    fn a_blocked_route_is_refused_for_everyone() {
        let (l, e) = (lage(), einst());
        for projekt in [None, Some("q"), Some("o")] {
            assert_eq!(
                code(l.pruefen(&lauf("r2", projekt), &e)),
                Err((
                    "route_gesperrt".to_owned(),
                    "Route r2 ist gesperrt: Vertrag in Prüfung".to_owned()
                ))
            );
        }
        let eval = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rp", "status": "evaluierung", "grund": "nur Evaluierung"},
                              {"route": "rl", "status": "frei", "grund": "geprüft"}]}))
        .expect("Lage");
        assert_eq!(
            code(eval.pruefen(&lauf("rp", None), &e)),
            Err((
                "route_gesperrt".to_owned(),
                "Route rp ist in Evaluierung: nur Evaluierung".to_owned()
            ))
        );
        // without zones an open route has none and passes
        assert_eq!(code(eval.pruefen(&lauf("rl", None), &e)), Ok(None));
        // a route without an entry is blocked
        for l in [&eval, &Lage::default()] {
            assert_eq!(
                code(l.pruefen(&lauf("rx", None), &e)),
                Err((
                    "route_gesperrt".to_owned(),
                    "Route rx ist gesperrt: kein Eintrag in der Routenlage".to_owned()
                ))
            );
        }
    }

    /// A129: in Q (`kundendaten`) over RP the start is refused with zone, class and rule; in Q over RL and in O over RP it passes
    /// with the zone of the route. Without a project the class is `vorgabestufe`; a route without a zone is refused with zones.
    #[test]
    fn a_zone_that_may_not_see_the_class_refuses_with_zone_class_and_rule() {
        let (l, e) = (lage(), einst());
        let nein = Err((
            "zone_klasse".to_owned(),
            "Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche"
                .to_owned(),
        ));
        assert_eq!(code(l.pruefen(&lauf("rp", Some("q")), &e)), nein);
        assert_eq!(
            code(l.pruefen(&lauf("rl", Some("q")), &e)),
            Ok(Some("LOCAL".to_owned()))
        );
        assert_eq!(
            code(l.pruefen(&lauf("rp", Some("o")), &e)),
            Ok(Some("PUBLIC".to_owned()))
        );
        assert_eq!(code(l.pruefen(&lauf("rp", None), &e)), nein);
        assert_eq!(code(l.pruefen(&lauf("rp", Some("unbekannt")), &e)), nein);
        assert_eq!(
            code(l.pruefen(&lauf("rx", Some("o")), &e)),
            Err((
                "zone_fehlt".to_owned(),
                "Route rx hat keine Zone".to_owned()
            ))
        );
        // a class the settings do not know never passes, and a zone `keine` admits no class
        let fremd = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rl", "status": "frei", "grund": "g"}, {"route": "rp", "status": "frei", "grund": "g"}],
            "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "LOCAL", "klassen": "alle", "regel": "alle",
                       "routen": ["rl"]},
                      {"schluessel": "z5", "name": "Z5", "praefix": "UNSAFE", "klassen": "keine", "regel": "nicht nutzen",
                       "routen": ["rp"]}],
            "projekte": [{"schluessel": "q", "klasse": "geheim", "ordner": ordner("q")}]}))
        .expect("Lage");
        assert!(code(fremd.pruefen(&lauf("rl", Some("q")), &e)).is_err());
        assert_eq!(
            code(fremd.pruefen(&lauf("rl", None), &e)),
            Ok(Some("LOCAL".to_owned()))
        );
        assert_eq!(
            code(fremd.pruefen(&lauf("rp", Some("q")), &e)).map_err(|f| f.0),
            Err("zone_klasse".to_owned())
        );
        assert_eq!(
            fremd.felder("rp"),
            json!({"status": "frei", "grund": "Regel: nicht nutzen", "zone": {"name": "Z5", "praefix": "UNSAFE"},
                   "waehlbar": false})
            .as_object()
            .cloned()
            .expect("Objekt")
        );
    }

    /// With a customer the class is the highest one, whatever the project says; the zone LOCAL admits it.
    #[test]
    fn a_customer_has_the_highest_class() {
        let l = lage();
        // `vorgabestufe` below the highest class: only the customer lifts the class
        let e = einstellungen::lesen(
            br#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"oeffentlich",
            "routen":[{"schluessel":"rp","art":"cloud","klasse":"intern"}],
            "kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
        )
        .expect("Einstellungen");
        for projekt in [None, Some("o"), Some("unbekannt")] {
            let ohne = lauf("rp", projekt);
            assert_eq!(code(l.pruefen(&ohne, &e)), Ok(Some("PUBLIC".to_owned())));
            let mit = Lauf {
                kunde: Some("k"),
                ..ohne
            };
            assert_eq!(
                code(l.pruefen(&mit, &e)),
                Err((
                    "zone_klasse".to_owned(),
                    "Zone Z4 [PUBLIC] darf die Klasse kundendaten nicht sehen, Regel: nur öffentliche".to_owned()
                ))
            );
            let lokal = Lauf { route: "rl", ..mit };
            assert_eq!(code(l.pruefen(&lokal, &e)), Ok(Some("LOCAL".to_owned())));
        }
        // without a customer and without a name, the folder of `q` still counts with the class of `q`, and a project of a lower
        // class than `vorgabestufe` does not lower it when the start does not name it
        let still = |arbeitsordner, einst: &einstellungen::Einstellungen| {
            let lauf = Lauf {
                arbeitsordner,
                ..lauf("rp", None)
            };
            code(l.pruefen(&lauf, einst)).map_err(|f| f.0)
        };
        assert_eq!(still(ordner("q"), &e), Err("zone_klasse".to_owned()));
        // the refusal names the class of the folder, not a `vorgabestufe` between the lowest and the highest class
        let mitte = einstellungen::lesen(
            br#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"intern",
            "routen":[{"schluessel":"rp","art":"cloud","klasse":"intern"}],
            "kunden":[],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#,
        )
        .expect("Einstellungen");
        for (wo, klasse) in [("q", "kundendaten"), ("o", "intern")] {
            let lauf = Lauf {
                arbeitsordner: ordner(wo),
                ..lauf("rp", None)
            };
            assert_eq!(
                code(l.pruefen(&lauf, &mitte)).map_err(|f| f.1),
                Err(format!(
                    "Zone Z4 [PUBLIC] darf die Klasse {klasse} nicht sehen, Regel: nur öffentliche"
                ))
            );
        }
        assert_eq!(still(ordner("o"), &e), Ok(Some("PUBLIC".to_owned())));
        assert_eq!(still(ordner("o"), &einst()), Err("zone_klasse".to_owned()));
    }

    /// The project against the measured working folder: the innermost project holds a folder; every other name is refused there, and a
    /// project of the file is refused outside its folder.
    #[test]
    fn the_project_is_the_one_of_the_working_folder() {
        const TIEF: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/stelle");
        let e = einst();
        // `q` holds two projects, one before it in the file and one after it
        let sys = format!("{}/sys", ordner("q"));
        let l = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rl", "status": "frei", "grund": "g"}],
            "projekte": [{"schluessel": "innen", "klasse": "intern", "ordner": TIEF},
                         {"schluessel": "q", "klasse": "intern", "ordner": ordner("q")},
                         {"schluessel": "danach", "klasse": "intern", "ordner": &sys},
                         {"schluessel": "o", "klasse": "intern", "ordner": ordner("o")},
                         {"schluessel": "weg", "klasse": "intern", "ordner": format!("{}/fehlt", ordner("o"))}]}))
        .expect("Lage");
        let pruefen = |projekt: Option<&str>, arbeitsordner: &str| {
            let lauf = Lauf {
                route: "rl",
                projekt,
                kunde: None,
                arbeitsordner,
            };
            code(l.pruefen(&lauf, &e)).map_err(|(c, t)| {
                assert_eq!(c, "projekt_ordner");
                t
            })
        };
        let nein = |p: &str| Err(format!("Projekt {p} passt nicht zum Arbeitsordner"));
        let unter_q = format!("{}/mcp_hub", ordner("q"));
        for (projekt, wo, soll) in [
            (Some("q"), ordner("q"), Ok(None)),
            (Some("q"), &unter_q, Ok(None)),
            (Some("danach"), &sys, Ok(None)),
            (Some("q"), &sys, nein("q")),
            (Some("q"), TIEF, nein("q")),
            (Some("innen"), TIEF, Ok(None)),
            (Some("innen"), ordner("q"), nein("innen")),
            (Some("o"), ordner("q"), nein("o")),
            (Some("q"), ordner(""), nein("q")),
            (Some("weg"), ordner("o"), nein("weg")),
            (Some("fremd"), ordner("q"), nein("fremd")),
            (Some("fremd"), ordner(""), Ok(None)),
            (None, ordner("q"), Ok(None)),
            (None, ordner(""), Ok(None)),
        ] {
            assert_eq!(pruefen(projekt, wo), soll, "{projekt:?} in {wo}");
        }
        let fehlt = format!("{}/fehlt", ordner("q"));
        for projekt in [Some("q"), None] {
            assert_eq!(
                pruefen(projekt, &fehlt),
                Err("Projekt des Arbeitsordners nicht messbar".to_owned())
            );
        }
        // two entries for one folder in two spellings: nobody can choose the lower class
        let doppelt = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rl", "status": "frei", "grund": "g"}],
            "projekte": [{"schluessel": "q", "klasse": "intern", "ordner": ordner("q")},
                         {"schluessel": "o", "klasse": "oeffentlich", "ordner": format!("{}/../src", ordner("q"))}]}))
        .expect("Lage");
        for projekt in [Some("q"), Some("o"), None] {
            let lauf = Lauf {
                arbeitsordner: ordner("q"),
                ..lauf("rl", projekt)
            };
            assert_eq!(
                code(doppelt.pruefen(&lauf, &e)),
                Err((
                    "projekt_ordner".to_owned(),
                    "Arbeitsordner gehört zu mehreren Projekten".to_owned()
                ))
            );
        }
        // a file without projects measures nothing
        let ohne = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rl", "status": "frei", "grund": "g"}]}))
        .expect("Lage");
        let lauf = Lauf {
            arbeitsordner: &fehlt,
            ..lauf("rl", Some("q"))
        };
        assert_eq!(code(ohne.pruefen(&lauf, &e)), Ok(None));
    }

    /// The routes that the settings do not have: from both lists, each once, in the order of the file.
    #[test]
    fn the_routes_the_settings_do_not_have() {
        let l = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "r3", "status": "gesperrt", "grund": "g"},
                              {"route": "rl", "status": "frei", "grund": "g"}],
            "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "L", "klassen": "alle", "regel": "r",
                       "routen": ["rp", "r9", "r3"]}]}))
        .expect("Lage");
        assert_eq!(Quelle::Gelesen(l).fremde(&einst()), ["r3", "r9"]);
        assert_eq!(
            Quelle::Gelesen(lage()).fremde(&einst()),
            Vec::<String>::new()
        );
        assert_eq!(Quelle::Ohne.fremde(&einst()), Vec::<String>::new());
        assert_eq!(Quelle::Unlesbar.fremde(&einst()), Vec::<String>::new());
    }

    /// The four fields of version 3: an open route has `grund` `null`; a blocked one keeps its status and reason; with zones a
    /// route without one is not waehlbar and says why.
    #[test]
    fn the_fields_of_version_3() {
        let l = lage();
        let f = |r: &str| Value::Object(l.felder(r));
        assert_eq!(
            f("rl"),
            json!({"status": "frei", "grund": null, "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true})
        );
        assert_eq!(
            f("r2"),
            json!({"status": "gesperrt", "grund": "Vertrag in Prüfung", "zone": {"name": "Z4", "praefix": "PUBLIC"},
                   "waehlbar": false})
        );
        assert_eq!(
            f("rx"),
            json!({"status": "frei", "grund": "Route hat keine Zone", "zone": null, "waehlbar": false})
        );
        let ohne = Lage::default();
        assert_eq!(
            Value::Object(ohne.felder("rx")),
            json!({"status": "gesperrt", "grund": "kein Eintrag in der Routenlage", "zone": null, "waehlbar": false})
        );
        let offen = Lage::lesen(&json!({"fassung": 1,
            "routen_status": [{"route": "rx", "status": "frei", "grund": "g"}]}))
        .expect("Lage");
        assert_eq!(
            Value::Object(offen.felder("rx")),
            json!({"status": "frei", "grund": null, "zone": null, "waehlbar": true})
        );
    }

    /// The form is closed: every violation gives no `Lage`.
    #[test]
    fn the_form_is_closed() {
        let gut = json!({"fassung": 1, "routen_status": [], "zonen": [], "projekte": []});
        assert_eq!(Lage::lesen(&gut), Some(Lage::default()));
        assert_eq!(Lage::lesen(&json!({"fassung": 1})), Some(Lage::default()));
        let zone = |routen: Value| json!({"schluessel": "z1", "name": "Z1", "praefix": "L", "klassen": "alle", "regel": "r", "routen": routen});
        let projekt = |s: &str, o: &str| json!({"schluessel": s, "klasse": "a", "ordner": o});
        let zwei = json!({"fassung": 1, "projekte": [projekt("q", ordner("q")), projekt("o", ordner("o"))]});
        assert!(Lage::lesen(&zwei).is_some());
        for schlecht in [
            json!([]),
            json!({}),
            json!({"fassung": 2}),
            json!({"fassung": 1, "x": 1}),
            json!({"fassung": 1, "routen_status": {}}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "offen", "grund": "g"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei", "grund": ""}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei", "grund": "a\nb"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei", "grund": "x".repeat(201)}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei", "grund": "g", "seit": "2026-12-18"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r", "status": "frei", "grund": "g"},
                                                   {"route": "r", "status": "gesperrt", "grund": "g"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "R2", "status": "gesperrt", "grund": "g"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "r2 ", "status": "gesperrt", "grund": "g"}]}),
            json!({"fassung": 1, "routen_status": [{"route": "", "status": "gesperrt", "grund": "g"}]}),
            json!({"fassung": 1, "routen_status": [{"route": 2, "status": "gesperrt", "grund": "g"}]}),
            json!({"fassung": 1, "zonen": [zone(json!(["R"]))]}),
            json!({"fassung": 1, "zonen": [zone(json!(["r", "r"]))]}),
            json!({"fassung": 1, "zonen": [zone(json!(["r"])), {"schluessel": "z2", "name": "Z2", "praefix": "P",
                "klassen": "alle", "regel": "r", "routen": ["r"]}]}),
            json!({"fassung": 1, "zonen": [zone(json!(["r"])), zone(json!(["s"]))]}),
            json!({"fassung": 1, "zonen": [zone(json!(["r"])), {"schluessel": "z1", "name": "Z9", "praefix": "P",
                "klassen": "alle", "regel": "r", "routen": ["s"]}]}),
            json!({"fassung": 1, "zonen": [{"schluessel": "Z1", "name": "Z1", "praefix": "L", "klassen": "alle", "regel": "r",
                "routen": []}]}),
            json!({"fassung": 1, "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "L", "klassen": "nur", "regel": "r",
                "routen": []}]}),
            json!({"fassung": 1, "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "", "klassen": "alle", "regel": "r",
                "routen": []}]}),
            json!({"fassung": 1, "zonen": [{"schluessel": "z1", "name": "Z1", "praefix": "L", "klassen": "alle",
                "routen": []}]}),
            json!({"fassung": 1, "projekte": [projekt("q", ordner("q")), projekt("q", ordner("o"))]}),
            json!({"fassung": 1, "projekte": [projekt("q", ordner("q")), projekt("o", ordner("q"))]}),
            json!({"fassung": 1, "projekte": [projekt("Q", ordner("q"))]}),
            json!({"fassung": 1, "projekte": [projekt("q", "src")]}),
            json!({"fassung": 1, "projekte": [projekt("q", "")]}),
            json!({"fassung": 1, "projekte": [{"schluessel": "q", "klasse": "a"}]}),
            json!({"fassung": 1, "projekte": [{"schluessel": "q", "ordner": ordner("q")}]}),
        ] {
            assert_eq!(Lage::lesen(&schlecht), None, "{schlecht}");
        }
        let viele: Vec<Value> = (0..=LISTE_MAX)
            .map(|i| json!({"route": format!("r{i}"), "status": "frei", "grund": "g"}))
            .collect();
        assert_eq!(
            Lage::lesen(&json!({"fassung": 1, "routen_status": viele})),
            None
        );
        let genug = &viele[..LISTE_MAX];
        assert!(Lage::lesen(&json!({"fassung": 1, "routen_status": genug})).is_some());
        assert!(ist_schluessel("a") && ist_schluessel("0a._-") && ist_schluessel(&"a".repeat(64)));
        assert!(
            !ist_schluessel("")
                && !ist_schluessel("-a")
                && !ist_schluessel(&"a".repeat(65))
                && !ist_schluessel("aB")
        );
    }

    /// `Startwahl` of version 3: without the key unchanged; with the file the four fields per route; with a file that cannot be read
    /// every route blocked and every start refused.
    #[test]
    fn startwahl_of_version_3_and_the_unreadable_file() {
        let e = einst();
        let alt = json!({"fassung": 1, "harness": [], "routen": [{"schluessel": "rl", "modell": null}, {"art": "cloud"}],
                         "kunden": [null]});
        assert_eq!(Quelle::Ohne.startwahl(alt.clone()), alt);
        assert_eq!(
            code(Quelle::Ohne.pruefen(&lauf("r2", None), &e).map(|_| None)),
            Ok(None)
        );
        let neu = Quelle::Gelesen(lage()).startwahl(alt.clone());
        assert_eq!(
            neu,
            json!({"fassung": 3, "harness": [], "kunden": [null],
                   "routen": [{"schluessel": "rl", "modell": null, "status": "frei", "grund": null,
                               "zone": {"name": "Z1", "praefix": "LOCAL"}, "waehlbar": true},
                              {"art": "cloud"}]})
        );
        let zu = Quelle::Unlesbar.startwahl(alt);
        assert_eq!(zu["fassung"], 3);
        assert_eq!(
            zu["routen"][0],
            json!({"schluessel": "rl", "modell": null, "status": "gesperrt", "grund": "Routenlage nicht lesbar",
                   "zone": null, "waehlbar": false})
        );
        let a = Quelle::Unlesbar
            .pruefen(&lauf("rl", None), &e)
            .expect_err("unlesbar");
        assert_eq!(
            (a.grund.as_str(), a.code.as_str(), a.text.as_str()),
            (
                "routenlage_unlesbar",
                "routenlage_unlesbar",
                "Routenlage nicht lesbar"
            )
        );
        assert_eq!(
            Quelle::Gelesen(lage())
                .pruefen(&lauf("rl", Some("q")), &e)
                .ok(),
            Some(Some(json!({"name": "Z1", "praefix": "LOCAL"})))
        );
        assert_eq!(
            Quelle::Gelesen(lage()).zone_anzeige("rp"),
            Some(json!({"name": "Z4", "praefix": "PUBLIC"}))
        );
        assert_eq!(Quelle::Gelesen(lage()).zone_anzeige("rx"), None);
        assert_eq!(Quelle::Unlesbar.zone_anzeige("rp"), None);
        assert_eq!(Quelle::laden(None), Quelle::Ohne);
        assert_eq!(Quelle::laden(Some("/gibt/es/nicht.json")), Quelle::Unlesbar);
    }

    /// The file: a regular file within the bound; a folder, a missing file, a file over the bound and broken JSON give none.
    #[test]
    fn the_file_is_read_within_its_bound() {
        let ordner = std::env::temp_dir().join(format!("routenlage-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).expect("Ordner");
        let pfad = ordner.join("lage.json");
        let p = pfad.to_string_lossy().into_owned();
        std::fs::write(
            &pfad,
            br#"{"fassung":1,"routen_status":[{"route":"r2","status":"gesperrt","grund":"g"}]}"#,
        )
        .expect("schreiben");
        assert!(Lage::laden(&p).is_some());
        std::fs::write(&pfad, b"{").expect("schreiben");
        assert_eq!(Lage::laden(&p), None);
        let gross = format!(r#"{{"fassung":1,"x":"{}"}}"#, "a".repeat(70_000));
        std::fs::write(&pfad, gross).expect("schreiben");
        assert_eq!(Lage::laden(&p), None);
        assert_eq!(Lage::laden(&ordner.to_string_lossy()), None);
        assert_eq!(Lage::laden(&ordner.join("fehlt").to_string_lossy()), None);
        std::fs::remove_dir_all(&ordner).expect("aufräumen");
    }

    /// The bound exactly: a file of [`LAGE_MAX`] bytes is read whole (the closing brace is its last byte), a file of one byte more
    /// is none, even when its first [`LAGE_MAX`] bytes are a valid file.
    #[test]
    fn the_bound_is_exact() {
        let ordner = std::env::temp_dir().join(format!("routenlage-grenze-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).expect("Ordner");
        let pfad = ordner.join("lage.json");
        let p = pfad.to_string_lossy().into_owned();
        let kern =
            r#"{"fassung":1,"routen_status":[{"route":"r2","status":"gesperrt","grund":"g"}]}"#;
        let max = usize::try_from(LAGE_MAX).expect("Grenze");
        let vorne = format!("{}{kern}", " ".repeat(max - kern.len()));
        assert_eq!(vorne.len(), max);
        std::fs::write(&pfad, &vorne).expect("schreiben");
        let gelesen = Lage::laden(&p).expect("genau an der Grenze");
        assert_eq!(gelesen.status("r2").0, Status::Gesperrt);
        let hinten = format!("{kern}{}", " ".repeat(max + 1 - kern.len()));
        assert_eq!(hinten.len(), max + 1);
        std::fs::write(&pfad, &hinten).expect("schreiben");
        assert_eq!(Lage::laden(&p), None);
        std::fs::remove_dir_all(&ordner).expect("aufräumen");
    }
}
