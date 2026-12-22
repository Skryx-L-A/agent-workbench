//! The running version from the chain of the rollout (R1, section 8.6): the service reads the chain `ausrollen`, plays
//! every new line `kern.ausgerollt` after the line it took over last, and checks each one against the slips it issued
//! and signed itself. Fail closed: any finding leaves the state as it was, and the platform tells the core that the
//! running version is not proven ([`crate::dienst::Umgebung::stand_belegt`]); then the orchestrator alone confirms
//! nothing (`anker.mensch_noetig`).

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::dienst::bauschein_form;
use crate::json::{ist_hex64, lies_streng};
use crate::signatur::{Verifizierer, signiert};
use crate::stamm::Stamm;
use crate::zustand::{Dienst, Kurzstand, Rueckmeldung};

/// The chain of the rollout as the platform found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kettenlage {
    /// There is no folder of the chain: no rollout has written a line yet.
    Fehlt,
    /// The folder or a file of the chain fails its rights, cannot be read, or the check of contract 5 (section 5.4)
    /// found a break; the text is the reason for the system log.
    Gebrochen(String),
    /// The lines of the chain in its order, each without its line feed. The platform checked the folder with contract 5
    /// before; the core checks the links once more.
    Zeilen(Vec<String>),
}

/// Why the running version is not proven. The text goes to the system log, never into an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Befund {
    /// The chain is missing although the service took over a line of it before, or although the rollout reported.
    KetteFehlt,
    /// The platform found the chain broken or with wrong rights.
    KetteGebrochen,
    /// A line is no canonical object or its `vorher` is not the sha256 of the line before (a changed, removed or moved
    /// line).
    Hash,
    /// The line the service took over last is no longer in the chain (the chain was cut or rewritten).
    Umgeschrieben,
    /// A line `kern.ausgerollt` without its closed fields.
    Form,
    /// The id of a line is no slip this service issued and still holds, or a slip it aborted.
    Fremd,
    /// The build slip of the slip is missing, not in form, not signed by a key of `schluessel.bau`, or names another
    /// package or version.
    Signatur,
    /// The line does not start from the running version, the way back does not go to the predecessor, or an id comes
    /// twice.
    Reihenfolge,
    /// Action, package or version of the line differ from the slip of its id.
    Abweichung,
    /// The report `stand.json` names another running version or predecessor than the chain, or is missing after a
    /// rollout.
    Rueckmeldung,
}

impl Befund {
    /// The reason for the system log.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Befund::KetteFehlt => "kette_fehlt",
            Befund::KetteGebrochen => "kette_gebrochen",
            Befund::Hash => "hash",
            Befund::Umgeschrieben => "umgeschrieben",
            Befund::Form => "form",
            Befund::Fremd => "fremd",
            Befund::Signatur => "signatur",
            Befund::Reihenfolge => "reihenfolge",
            Befund::Abweichung => "abweichung",
            Befund::Rueckmeldung => "rueckmeldung",
        }
    }
}

/// One line `kern.ausgerollt` in its closed fields.
struct Ausgerollt {
    aktion: String,
    alt: String,
    kennung: String,
    fassung: u64,
    paket: String,
}

fn ausgerollt(w: &Map<String, Value>) -> Option<Ausgerollt> {
    let s = |f: &str| w.get(f).and_then(Value::as_str).map(str::to_owned);
    Some(Ausgerollt {
        aktion: s("aktion")?,
        alt: s("alt_paket_sha256").filter(|p| ist_hex64(p))?,
        kennung: s("kennung")?,
        fassung: w.get("kern_fassung").and_then(Value::as_u64)?,
        paket: s("paket_sha256").filter(|p| ist_hex64(p))?,
    })
}

fn kurz(paket: &str, fassung: u64) -> Kurzstand {
    Kurzstand {
        paket_sha256: paket.to_owned(),
        kern_fassung: fassung,
    }
}

/// Each line as an object with the sha256 of its raw bytes.
type Verkettet = Vec<(Map<String, Value>, String)>;

/// The lines as objects, with the links checked from 64 zeros on, and the sha256 of each line.
fn verkettet(zeilen: &[String]) -> Result<Verkettet, Befund> {
    let mut vorher = formate::kette::NULL_HASH.to_owned();
    let mut aus = Vec::with_capacity(zeilen.len());
    for roh in zeilen {
        let wert = lies_streng(roh.as_bytes()).ok_or(Befund::Hash)?;
        let Value::Object(w) = wert else {
            return Err(Befund::Hash);
        };
        if w.get("vorher").and_then(Value::as_str) != Some(vorher.as_str()) {
            return Err(Befund::Hash);
        }
        vorher = formate::kette::sha256_hex(roh.as_bytes());
        aus.push((w, vorher.clone()));
    }
    Ok(aus)
}

/// Every line of the chain is taken over: each slip with a line `kern.ausgerollt` may go after its `bis_ms`, not before
/// (section 8.4).
fn markieren(z: &mut Dienst, zeilen: &Verkettet) {
    for (w, _) in zeilen {
        if w.get("aktionsname").and_then(Value::as_str) != Some("kern.ausgerollt") {
            continue;
        }
        let kennung = w.get("kennung").and_then(Value::as_str);
        for s in z
            .scheine
            .iter_mut()
            .filter(|s| Some(s.kennung.as_str()) == kennung)
        {
            s.uebernommen = true;
        }
    }
}

/// Brings running version and predecessor of `z` to the chain of the rollout (R1). `lage` is the chain, `rueck` the
/// report `stand.json` if the platform found a valid one, `stamm` gives the keys of the build service.
///
/// `Ok(true)`: the state changed (new running version or predecessor, a new last line, or a slip whose line is now taken
/// over, [`crate::zustand::Schein::uebernommen`]) and must be written before the request. `Ok(false)`: nothing new. `Err`: the running version is not proven; `z` is as before.
///
/// # Errors
/// A [`Befund`] for the first check that fails.
pub fn nachfuehren(
    z: &mut Dienst,
    lage: &Kettenlage,
    rueck: Option<&Rueckmeldung>,
    stamm: &Stamm,
    signaturen: &dyn Verifizierer,
) -> Result<bool, Befund> {
    let zeilen = match lage {
        Kettenlage::Gebrochen(_) => return Err(Befund::KetteGebrochen),
        // no chain: only right while the service took over no line of it; the report is checked below as for an
        // empty chain
        Kettenlage::Fehlt if z.ausrollen_letzte.is_some() => return Err(Befund::KetteFehlt),
        Kettenlage::Fehlt => Vec::new(),
        Kettenlage::Zeilen(zeilen) => verkettet(zeilen)?,
    };
    let start = match &z.ausrollen_letzte {
        None => 0,
        Some(letzte) => {
            zeilen
                .iter()
                .position(|(_, sha)| sha == letzte)
                .ok_or(Befund::Umgeschrieben)?
                + 1
        }
    };
    let mut laufend = kurz(&z.laufend.paket_sha256, z.laufend.kern_fassung);
    let mut vorgaenger = z
        .vorgaenger
        .as_ref()
        .map(|v| kurz(&v.paket_sha256, v.kern_fassung));
    let mut gesehen = BTreeSet::new();
    let mut ausgerollt_je = false;
    for (i, (w, _)) in zeilen.iter().enumerate() {
        if w.get("aktionsname").and_then(Value::as_str) != Some("kern.ausgerollt") {
            continue;
        }
        ausgerollt_je = true;
        if i < start {
            continue;
        }
        let a = ausgerollt(w).ok_or(Befund::Form)?;
        if !gesehen.insert(a.kennung.clone()) {
            return Err(Befund::Reihenfolge);
        }
        // the id must be a slip this service issued and signed, not aborted (an aborted slip never rolls out, A5)
        let schein = z
            .scheine
            .iter()
            .find(|s| s.kennung == a.kennung)
            .filter(|s| !z.abbrueche.contains(&s.kennung))
            .ok_or(Befund::Fremd)?;
        if schein.aktion != a.aktion
            || schein.paket_sha256 != a.paket
            || schein.kern_fassung != a.fassung
        {
            return Err(Befund::Abweichung);
        }
        let roh = schein.bauschein.as_ref().ok_or(Befund::Signatur)?;
        let b = bauschein_form(roh).ok_or(Befund::Signatur)?;
        if !signiert(roh, &stamm.schluessel_bau, signaturen)
            || b.paket_sha256 != a.paket
            || b.kern_fassung != a.fassung
        {
            return Err(Befund::Signatur);
        }
        if a.alt != laufend.paket_sha256 {
            return Err(Befund::Reihenfolge);
        }
        let neu = kurz(&a.paket, a.fassung);
        match a.aktion.as_str() {
            "ausrollen" => {
                vorgaenger = Some(std::mem::replace(&mut laufend, neu));
            }
            "zurueck" => {
                if vorgaenger.as_ref() != Some(&neu) {
                    return Err(Befund::Reihenfolge);
                }
                laufend = neu;
                vorgaenger = None;
            }
            _ => return Err(Befund::Form),
        }
    }
    // the report must say the same; after a rollout it must be there
    match rueck {
        Some(m) if m.laufend != laufend || m.vorgaenger != vorgaenger => {
            return Err(Befund::Rueckmeldung);
        }
        None if ausgerollt_je => return Err(Befund::Rueckmeldung),
        _ => {}
    }
    // every new version came from a slip of this service, so the state knows it with its build slip; the highest
    // version does not change: the service raised it when it issued the slip
    let mut neu = z.clone();
    neu.uebernehmen(&Rueckmeldung {
        hoechste_fassung: z.hoechste_fassung,
        laufend: laufend.clone(),
        vorgaenger: vorgaenger.clone(),
    });
    let ist = |s: &crate::zustand::Stand| kurz(&s.paket_sha256, s.kern_fassung);
    if ist(&neu.laufend) != laufend || neu.vorgaenger.as_ref().map(ist) != vorgaenger {
        return Err(Befund::Abweichung);
    }
    neu.ausrollen_letzte = zeilen.last().map(|(_, sha)| sha.clone());
    markieren(&mut neu, &zeilen);
    let geaendert = neu != *z;
    *z = neu;
    Ok(geaendert)
}

#[cfg(test)]
mod tests;
