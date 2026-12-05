//! The store of contract 9 (section 4) without the system: its limits, codes and forms (`schluessel.json`, `zuordnung.json`), the
//! pseudonym, and the course of `oeffnen` and `person` over an [`Ablage`], the calls of the system on one open folder. The Unix
//! store (`personen`) takes the forms from here; under Windows the store is [`SpeicherAuf`] over the folder of the system part
//! (contract 6, section 16.5). Any doubt is an error (fail closed).

use std::collections::BTreeMap;
use std::sync::Mutex;

use formate::kette::kanonisch;
use serde_json::{Map, Value, json};

use crate::Personenspeicher;
use crate::form;
use crate::pruefer::hmac_sha256;

/// The largest `zuordnung.json` in bytes.
pub const ZUORDNUNG_MAX: usize = 33_554_432;
/// The largest `schluessel.json` in bytes (many key changes, each about 100 bytes).
pub(super) const SCHLUESSEL_MAX: usize = 1_048_576;

/// The errors of `oeffnen` (contract 9, section 4) and of a write.
pub mod fehler {
    /// The folder or a file is no folder or file, a link, of another owner, or open for the group or others.
    pub const UNSICHER: &str = "speicher_unsicher";
    /// The folder or one above it holds an entry `.git`.
    pub const IM_REPO: &str = "speicher_im_repo";
    /// Only `schluessel.json` is missing.
    pub const SCHLUESSEL_FEHLT: &str = "schluessel_fehlt";
    /// Only `zuordnung.json` is missing.
    pub const ZUORDNUNG_FEHLT: &str = "zuordnung_fehlt";
    /// A file is not canonical, not of the form, or violates a rule of the form.
    pub const UNGUELTIG: &str = "speicher_ungueltig";
    /// The store would grow beyond its limit.
    pub const VOLL: &str = "speicher_voll";
    /// The system failed (reading, writing, the lock, the randomness).
    pub const IO: &str = "speicher_io";
}

/// 32 random bytes, or `None` when the system gives none.
pub type Zufall = Box<dyn Fn() -> Option<[u8; 32]> + Send + Sync>;

pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut aus, b| {
        let _ = write!(aus, "{b:02x}");
        aus
    })
}

pub(super) fn aus_hex(text: &str) -> Option<[u8; 32]> {
    if !form::hex(text, 64) {
        return None;
    }
    let mut aus = [0u8; 32];
    for (stelle, byte) in aus.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(stelle * 2..stelle * 2 + 2)?, 16).ok()?;
    }
    Some(aus)
}

/// The pseudonym of a secret under a key (contract 9, section 3).
#[must_use]
pub fn pseudonym(schluessel: &[u8; 32], geheimnis: &[u8; 32]) -> String {
    let mut nachricht = b"wb-person-pseudonym\n".to_vec();
    nachricht.extend_from_slice(geheimnis);
    let mac = hex(&hmac_sha256(schluessel, &nachricht));
    format!("ps_{}", &mac[..32])
}

/// Whether a new `zuordnung.json` of `laenge` bytes fits the store (contract 9: at most [`ZUORDNUNG_MAX`]).
pub(super) fn passt(laenge: usize) -> bool {
    laenge <= ZUORDNUNG_MAX
}

pub(super) fn text(wert: &Value) -> Result<Vec<u8>, &'static str> {
    let mut t = kanonisch(wert).map_err(|_| fehler::UNGUELTIG)?.into_bytes();
    t.push(b'\n');
    Ok(t)
}

/// The bytes are exactly the canonical form of their value with one LF; then the value.
fn kanonisch_lesen(bytes: &[u8]) -> Result<Map<String, Value>, &'static str> {
    let objekt = form::objekt_lesen(bytes).ok_or(fehler::UNGUELTIG)?;
    if text(&Value::Object(objekt.clone()))? != bytes {
        return Err(fehler::UNGUELTIG);
    }
    Ok(objekt)
}

fn genau(objekt: &Map<String, Value>, namen: &[&str]) -> bool {
    objekt.len() == namen.len() && namen.iter().all(|n| objekt.contains_key(*n))
}

/// `schluessel.json`: the running key is the last; `ab_ms` rises strictly; no key twice.
pub(super) fn schluessel_lesen(bytes: &[u8]) -> Result<[u8; 32], &'static str> {
    let o = kanonisch_lesen(bytes)?;
    let liste = o
        .get("schluessel")
        .and_then(Value::as_array)
        .filter(|_| genau(&o, &["fassung", "schluessel"]) && o["fassung"] == json!(1))
        .ok_or(fehler::UNGUELTIG)?;
    let mut vorher: Option<i64> = None;
    let mut gesehen = Vec::new();
    for e in liste {
        let e = e
            .as_object()
            .filter(|e| genau(e, &["ab_ms", "wert"]))
            .ok_or(fehler::UNGUELTIG)?;
        let ab = e["ab_ms"]
            .as_i64()
            .filter(|ab| vorher.is_none_or(|v| *ab > v))
            .ok_or(fehler::UNGUELTIG)?;
        let wert = e["wert"]
            .as_str()
            .and_then(aus_hex)
            .ok_or(fehler::UNGUELTIG)?;
        if gesehen.contains(&wert) {
            return Err(fehler::UNGUELTIG);
        }
        gesehen.push(wert);
        vorher = Some(ab);
    }
    gesehen.last().copied().ok_or(fehler::UNGUELTIG)
}

/// The state of `zuordnung.json` and the secrets by identifier.
type Zuordnung = (Map<String, Value>, BTreeMap<String, [u8; 32]>);

/// `zuordnung.json`: each person with a secret (unique), `seit_ms` and `texte`; the secrets by identifier.
pub(super) fn zuordnung_lesen(bytes: &[u8]) -> Result<Zuordnung, &'static str> {
    let o = kanonisch_lesen(bytes)?;
    let personen = o
        .get("personen")
        .and_then(Value::as_object)
        .filter(|_| genau(&o, &["fassung", "personen"]) && o["fassung"] == json!(1))
        .ok_or(fehler::UNGUELTIG)?;
    let mut geheimnisse = BTreeMap::new();
    for (kennung, p) in personen {
        let p = p
            .as_object()
            .filter(|p| genau(p, &["geheimnis", "seit_ms", "texte"]) && form::kennung(kennung))
            .ok_or(fehler::UNGUELTIG)?;
        let geheimnis = p["geheimnis"]
            .as_str()
            .and_then(aus_hex)
            .ok_or(fehler::UNGUELTIG)?;
        if p["seit_ms"].as_i64().is_none() || !p["texte"].is_object() {
            return Err(fehler::UNGUELTIG);
        }
        if geheimnisse.values().any(|g| *g == geheimnis) {
            return Err(fehler::UNGUELTIG);
        }
        geheimnisse.insert(kennung.clone(), geheimnis);
    }
    Ok((o, geheimnisse))
}

/// The calls of the system the store needs, on its one open folder: under Windows the own entries of `winsys` (contract 6,
/// section 16.5), in the tests a stand-in.
pub trait Ablage: Send + Sync {
    /// What holds the lock between processes until it is dropped.
    type Sperre;

    /// The file `name` of the folder, at most `max` + 1 bytes, or `Ok(None)` when it does not exist.
    ///
    /// # Errors
    /// [`fehler::UNSICHER`] for an entry that is no own file; [`fehler::IO`] for an error of reading.
    fn lesen(&self, name: &str, max: usize) -> Result<Option<Vec<u8>>, &'static str>;

    /// Replaces the file `name` atomically through the new own file `neu`: everything written and flushed, then renamed over
    /// `name`. On any error the old file stays and `neu` is removed.
    ///
    /// # Errors
    /// [`fehler::IO`].
    fn ersetzen(&self, name: &str, neu: &str, bytes: &[u8]) -> Result<(), &'static str>;

    /// The lock file `zuordnung.sperre` as an own file, made when it is missing.
    ///
    /// # Errors
    /// [`fehler::UNSICHER`].
    fn sperre_anlegen(&self) -> Result<(), &'static str>;

    /// Takes the lock on `zuordnung.sperre`, waiting for another holder.
    ///
    /// # Errors
    /// [`fehler::UNSICHER`] for a lock file that is no own file; [`fehler::IO`] when the lock fails.
    fn sperren(&self) -> Result<Self::Sperre, &'static str>;
}

/// Reads `name` with [`Ablage::lesen`]; more than `max` bytes are [`fehler::UNGUELTIG`].
fn lies(ablage: &impl Ablage, name: &str, max: usize) -> Result<Option<Vec<u8>>, &'static str> {
    match ablage.lesen(name, max)? {
        Some(b) if b.len() > max => Err(fehler::UNGUELTIG),
        b => Ok(b),
    }
}

/// Replaces `name` through a new file `.<name>.<16 hex of randomness>`.
fn ersetzen(
    ablage: &impl Ablage,
    name: &str,
    bytes: &[u8],
    zufall: &Zufall,
) -> Result<(), &'static str> {
    let marke = zufall().ok_or(fehler::IO)?;
    let neu = format!(".{name}.{}", hex(&marke[..8]));
    ablage.ersetzen(name, &neu, bytes)
}

/// The open store over an [`Ablage`].
pub struct SpeicherAuf<A: Ablage> {
    ablage: A,
    schluessel: [u8; 32],
    zufall: Zufall,
    /// One change at a time in this process; between processes the lock of the [`Ablage`].
    sperre: Mutex<()>,
}

impl<A: Ablage> SpeicherAuf<A> {
    /// `oeffnen(ordner, zufall, jetzt_ms)` of contract 9, section 4, in the order of its table, after the [`Ablage`] checked the
    /// folder itself: a new store gets a key and an empty assignment; one file alone is an error; both are read in their forms.
    /// Then the lock file.
    ///
    /// # Errors
    /// One of the codes in [`fehler`].
    pub fn oeffnen(ablage: A, zufall: Zufall, jetzt_ms: i64) -> Result<Self, &'static str> {
        let schluessel = lies(&ablage, "schluessel.json", SCHLUESSEL_MAX)?;
        let zuordnung = lies(&ablage, "zuordnung.json", ZUORDNUNG_MAX)?;
        let schluessel = match (schluessel, zuordnung) {
            (None, None) => {
                let wert = zufall().ok_or(fehler::IO)?;
                let s =
                    json!({"fassung": 1, "schluessel": [{"ab_ms": jetzt_ms, "wert": hex(&wert)}]});
                ersetzen(&ablage, "schluessel.json", &text(&s)?, &zufall)?;
                let z = json!({"fassung": 1, "personen": {}});
                ersetzen(&ablage, "zuordnung.json", &text(&z)?, &zufall)?;
                wert
            }
            (None, Some(_)) => return Err(fehler::SCHLUESSEL_FEHLT),
            (Some(_), None) => return Err(fehler::ZUORDNUNG_FEHLT),
            (Some(s), Some(z)) => {
                let wert = schluessel_lesen(&s)?;
                zuordnung_lesen(&z)?;
                wert
            }
        };
        ablage.sperre_anlegen()?;
        Ok(Self {
            ablage,
            schluessel,
            zufall,
            sperre: Mutex::new(()),
        })
    }

    /// `person(kennung, zufall, jetzt_ms)`: the pseudonym of a known person (`false`), or a new person with a new secret
    /// (`true`), under the lock.
    ///
    /// # Errors
    /// `feld_ungueltig:kennung`, `geheimnis_doppelt`, `speicher_voll` and the codes in [`fehler`].
    pub fn person(&self, kennung: &str, jetzt_ms: i64) -> Result<(String, bool), &'static str> {
        if !form::kennung(kennung) {
            return Err("feld_ungueltig:kennung");
        }
        let _innen = self.sperre.lock().map_err(|_| fehler::IO)?;
        let _aussen = self.ablage.sperren()?;
        let bytes =
            lies(&self.ablage, "zuordnung.json", ZUORDNUNG_MAX)?.ok_or(fehler::ZUORDNUNG_FEHLT)?;
        let (mut stand, geheimnisse) = zuordnung_lesen(&bytes)?;
        if let Some(g) = geheimnisse.get(kennung) {
            return Ok((pseudonym(&self.schluessel, g), false));
        }
        let geheimnis = (self.zufall)().ok_or(fehler::IO)?;
        if geheimnisse.values().any(|g| *g == geheimnis) {
            return Err("geheimnis_doppelt");
        }
        stand
            .get_mut("personen")
            .and_then(Value::as_object_mut)
            .ok_or(fehler::UNGUELTIG)?
            .insert(
                kennung.to_owned(),
                json!({"geheimnis": hex(&geheimnis), "seit_ms": jetzt_ms, "texte": {}}),
            );
        let neu = text(&Value::Object(stand))?;
        if !passt(neu.len()) {
            return Err(fehler::VOLL);
        }
        ersetzen(&self.ablage, "zuordnung.json", &neu, &self.zufall)?;
        Ok((pseudonym(&self.schluessel, &geheimnis), true))
    }
}

impl<A: Ablage> Personenspeicher for SpeicherAuf<A> {
    fn pseudonym(&self, kennung: &str, jetzt_ms: i64) -> Option<String> {
        self.person(kennung, jetzt_ms).ok().map(|(ps, _)| ps)
    }
}

#[cfg(test)]
mod tests;
