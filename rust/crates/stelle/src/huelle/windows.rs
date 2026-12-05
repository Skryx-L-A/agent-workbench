//! The shell under Windows without the system (contract 6, section 16): the installation configuration in its Windows form
//! (16.4). Every function here is pure and builds on every system, so its cases (`faelle-windows/`) run on any machine; the
//! calls of the system stand in `crate::sys`.
//!
//! SECURITY: `kern` and `mensch` name exactly one person and the same one, `hub` only virtual service accounts and never the own
//! one, and no permission names an app container (16.3). Any doubt makes the file invalid, and the point does not start.

use std::path::PathBuf;

use peerkanal::Erlaubnis;
use serde_json::{Map, Value};

use crate::{Aufrufer, form};

/// The name of the service at the service control manager, and of its virtual account `NT SERVICE\wb-stelle` (16.2).
pub const DIENST: &str = "wb-stelle";
/// The largest installation configuration in bytes (16.4, "Lesen").
pub const KONFIG_MAX: usize = 65_536;
/// The most permissions of one kind (section 14.1, point 2; 16.4 for `hub`).
pub const ERLAUBT_MAX: usize = 64;
/// The reason of every breach of the form (16.4).
pub const UNGUELTIG: &str = "konfig_ungueltig";

/// The kinds with a pipe, their keys in `erlaubt` and their pipe names, in the order of the pipes (16.4, "Ergebnis des Lesens").
pub const ARTEN: [(Aufrufer, &str, &str); 3] = [
    (Aufrufer::Kern, "kern", "stelle-kern"),
    (Aufrufer::Hub, "hub", "stelle-hub"),
    (Aufrufer::Mensch, "mensch", "stelle-mensch"),
];

/// The five paths of the configuration, in the order of the contract (16.4, "Pfade").
const PFADE: [&str; 5] = [
    "einstellungen",
    "schluessel_h1",
    "protokoll",
    "personenbezug",
    "vorgabe",
];

/// The installation configuration under Windows (section 14.1, point 2, in the form of 16.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KonfigWindows {
    /// The SIDs per kind, in the order of [`ARTEN`]. All three empty is the start form.
    pub erlaubt: [Vec<String>; 3],
    /// The settings file of contract 2 (kept by the administrators, 16.5).
    pub einstellungen: PathBuf,
    /// The key file of the checker `h1`.
    pub schluessel_h1: PathBuf,
    /// The folder of the chain.
    pub protokoll: PathBuf,
    /// The folder of the store of contract 9.
    pub personenbezug: PathBuf,
    /// The default of the admins for workers.
    pub vorgabe: PathBuf,
}

impl KonfigWindows {
    /// Whether this is the start form: all three lists empty; the point serves nobody (16.4, "Startform").
    #[must_use]
    pub fn startform(&self) -> bool {
        self.erlaubt.iter().all(Vec::is_empty)
    }

    /// The pipes that come into being: each kind with at least one SID, in the order of [`ARTEN`]; none in the start form.
    #[must_use]
    pub fn kanaele(&self) -> Vec<(Aufrufer, &'static str)> {
        ARTEN
            .iter()
            .zip(&self.erlaubt)
            .filter(|(_, sids)| !sids.is_empty())
            .map(|((art, _, name), _)| (*art, *name))
            .collect()
    }

    /// The permissions of the kind at `index` of [`ARTEN`] in the form of `peerkanal`, each without an app container.
    ///
    /// # Errors
    /// [`UNGUELTIG`] for a SID that `peerkanal` does not take (never after [`konfig_lesen_windows`]).
    pub fn erlaubnisse(&self, index: usize) -> Result<Vec<Erlaubnis>, &'static str> {
        self.erlaubt
            .get(index)
            .ok_or(UNGUELTIG)?
            .iter()
            .map(|sid| {
                Ok(Erlaubnis::Windows {
                    sid: peerkanal::Sid::neu(sid).map_err(|_| UNGUELTIG)?,
                    appcontainer_sid: None,
                })
            })
            .collect()
    }
}

/// One sub number of a SID: 1 to 10 digits, no leading zero except `0` itself, at most 4294967295.
fn teilzahl(text: &str) -> bool {
    (1..=10).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'))
        && text.parse::<u32>().is_ok()
}

/// `vorsatz` followed by exactly `anzahl` sub numbers joined by `-`.
fn sid_mit(text: &str, vorsatz: &str, anzahl: usize) -> bool {
    text.strip_prefix(vorsatz).is_some_and(|rest| {
        let teile: Vec<&str> = rest.split('-').collect();
        teile.len() == anzahl && teile.iter().all(|t| teilzahl(t))
    })
}

/// The SID of a person (16.4): `S-1-5-21-` (a local or domain account) or `S-1-12-1-` (Entra ID) and four sub numbers.
#[must_use]
pub fn sid_person(text: &str) -> bool {
    sid_mit(text, "S-1-5-21-", 4) || sid_mit(text, "S-1-12-1-", 4)
}

/// The SID of a virtual service account (16.4): `S-1-5-80-` and five sub numbers.
#[must_use]
pub fn sid_dienst(text: &str) -> bool {
    sid_mit(text, "S-1-5-80-", 5)
}

/// The SIDs of one list of `erlaubt`: at most [`ERLAUBT_MAX`] entries, each exactly `{"sid", "appcontainer_sid": null}`, the SID
/// in the form of its kind (`hub` a service, every other kind a person), never twice, and for `hub` never the own SID.
fn liste(wert: &Value, hub: bool, eigen: &str) -> Option<Vec<String>> {
    let eintraege = wert.as_array().filter(|l| l.len() <= ERLAUBT_MAX)?;
    let mut sids: Vec<String> = Vec::with_capacity(eintraege.len());
    for e in eintraege {
        let e = e
            .as_object()
            .filter(|e| e.len() == 2 && e.get("appcontainer_sid") == Some(&Value::Null))?;
        let sid = e.get("sid")?.as_str()?;
        let form = if hub {
            sid_dienst(sid) && sid != eigen
        } else {
            sid_person(sid)
        };
        if !form || sids.iter().any(|s| s == sid) {
            return None;
        }
        sids.push(sid.to_owned());
    }
    Some(sids)
}

/// A path of the configuration: the form of `winsys::windows_pfad` (16.4, "Pfade").
fn pfad(o: &Map<String, Value>, k: &str) -> Option<PathBuf> {
    let t = o.get(k)?.as_str()?;
    winsys::windows_pfad(t).then(|| PathBuf::from(t))
}

/// Reads the installation configuration in its Windows form (16.4) strictly: at most [`KONFIG_MAX`] bytes, one object read like a
/// frame (section 13.3), exactly the seven keys (no `ordner`), `fassung` the integer 1, `erlaubt` with exactly `kern`, `hub` and
/// `mensch`, the forms of the SIDs, either the start form (three empty lists) or one person in `kern` and the same one in
/// `mensch`, five paths in the form of `winsys::windows_pfad`, no two naming the same place (`winpfad::pfad_gleich`). Where the
/// paths lie is checked by the start at the handle (16.5), not here.
///
/// # Errors
/// [`UNGUELTIG`] for any other form.
pub fn konfig_lesen_windows(bytes: &[u8]) -> Result<KonfigWindows, &'static str> {
    if bytes.len() > KONFIG_MAX {
        return Err(UNGUELTIG);
    }
    let o = form::objekt_lesen(bytes).ok_or(UNGUELTIG)?;
    let schluessel = ["fassung", "erlaubt"];
    if o.len() != schluessel.len() + PFADE.len()
        || !schluessel.iter().chain(&PFADE).all(|k| o.contains_key(*k))
        || o["fassung"].as_u64() != Some(1)
    {
        return Err(UNGUELTIG);
    }
    let e = o["erlaubt"]
        .as_object()
        .filter(|e| e.len() == ARTEN.len())
        .ok_or(UNGUELTIG)?;
    let eigen = peerkanal::Sid::dienst(DIENST).map_err(|_| UNGUELTIG)?;
    let je = |k: &str| {
        e.get(k)
            .and_then(|w| liste(w, k == "hub", eigen.als_str()))
            .ok_or(UNGUELTIG)
    };
    let erlaubt = [je("kern")?, je("hub")?, je("mensch")?];
    let [kern, hub, mensch] = &erlaubt;
    let startform = kern.is_empty() && hub.is_empty() && mensch.is_empty();
    if !startform && (kern.len() != 1 || kern != mensch) {
        return Err(UNGUELTIG);
    }
    let pfade: Vec<PathBuf> = PFADE
        .iter()
        .map(|k| pfad(&o, k).ok_or(UNGUELTIG))
        .collect::<Result<_, _>>()?;
    for (i, a) in PFADE.iter().enumerate() {
        for b in &PFADE[i + 1..] {
            if winpfad::pfad_gleich(o[*a].as_str().unwrap_or(""), o[*b].as_str().unwrap_or("")) {
                return Err(UNGUELTIG);
            }
        }
    }
    let [
        einstellungen,
        schluessel_h1,
        protokoll,
        personenbezug,
        vorgabe,
    ]: [PathBuf; 5] = pfade.try_into().map_err(|_| UNGUELTIG)?;
    Ok(KonfigWindows {
        erlaubt,
        einstellungen,
        schluessel_h1,
        protokoll,
        personenbezug,
        vorgabe,
    })
}

pub mod start;

#[cfg(test)]
mod tests;
