//! The clients of the hub under Unix: the key holder over its socket (contract `halter`, sections 2.1, 3 and 4; role `hub`)
//! and the decision point over the channel `stelle-hub` (contract `stelle`, sections 13.3 and 14.1; kind `hub`). Both check
//! the other side with `peerkanal` before the first byte: the holder must run under the own uid in the folder
//! `/run/user/<uid>/wb-halter` (0700, socket 0600, both of the own uid), the point under the uid of the start file.
//! One connection per request; a request never carries a key.

use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use formate::kette::kanonisch;
use peerkanal::{ClientVorgabe, Code, Erwartet, Kennung};
use serde_json::{Map, Value, json};

use crate::hub::{Aufruf, Halter, HalterFehler, Stelle};
use crate::start::{Start, StelleOrt};

/// The deadline of a connection with the check of the other side.
const VERBINDEN_FRIST: Duration = Duration::from_secs(2);
/// How long the hub waits for an answer of the holder: its own deadline to the server (600 s) and a margin.
const HALTER_FRIST: Duration = Duration::from_mins(11);
/// How long the hub waits for an answer of the point.
const STELLE_FRIST: Duration = Duration::from_secs(5);
/// Largest line of the holder (contract `halter`, section 3).
const HALTER_ZEILE_MAX: usize = 33_554_432;
/// Largest line of the point (contract `stelle`, section 13.3).
const STELLE_ZEILE_MAX: usize = 2_097_152;

/// The code when the holder was not reached or answered outside the form.
pub const HALTER_FEHLER: &str = "hub.halter_fehler";
/// The code when the other side is not the holder (contract `halter`, section 2.1).
pub const HALTER_UNECHT: &str = "halter.dienst_unecht";
/// The code when the point was not reached or answered outside the form.
pub const STELLE_FEHLER: &str = "hub.stelle_fehler";

/// The fixed folder of the holder socket for `uid` (as the model path, contract 8, section 5.1).
#[must_use]
pub fn halter_ordner(uid: u32) -> PathBuf {
    PathBuf::from(format!("/run/user/{uid}/wb-halter"))
}

/// Reads one line up to LF, at most `max` bytes without the LF.
fn zeile_lesen(l: &mut impl Read, max: usize) -> Option<Vec<u8>> {
    let mut alles = Vec::new();
    let mut buf = [0u8; 16_384];
    loop {
        let n = l.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        alles.extend_from_slice(&buf[..n]);
        if let Some(i) = alles.iter().position(|b| *b == b'\n') {
            alles.truncate(i);
            return Some(alles);
        }
        if alles.len() > max {
            return None;
        }
    }
}

/// The client of the key holder.
pub struct HalterKlient {
    ordner: PathBuf,
    uid: u32,
    lauf: String,
    person: String,
    id: AtomicU64,
}

impl HalterKlient {
    /// A client for the run and the person of `start`, the holder of `uid` in `ordner`.
    #[must_use]
    pub fn neu(start: &Start, ordner: PathBuf, uid: u32) -> Self {
        Self {
            ordner,
            uid,
            lauf: start.lauf.clone(),
            person: start.person.clone(),
            id: AtomicU64::new(1),
        }
    }

    fn pruefen(&self) -> Result<(), HalterFehler> {
        let eigen = |p: &Path, modus: u32, ordner: bool| {
            std::fs::symlink_metadata(p).is_ok_and(|m| {
                m.uid() == self.uid
                    && m.mode() & 0o7777 == modus
                    && m.file_type().is_dir() == ordner
            })
        };
        if std::fs::symlink_metadata(&self.ordner).is_err() {
            return Err(HalterFehler::code(HALTER_FEHLER));
        }
        if !eigen(&self.ordner, 0o700, true)
            || !eigen(&self.ordner.join("halter.sock"), 0o600, false)
        {
            return Err(HalterFehler::code(HALTER_UNECHT));
        }
        Ok(())
    }

    /// One request; the answer with `ok: true`.
    fn anfrage(&self, mut o: Map<String, Value>) -> Result<Map<String, Value>, HalterFehler> {
        self.pruefen()?;
        let name = Kennung::neu("halter").map_err(|_| HalterFehler::code(HALTER_FEHLER))?;
        let mut l = peerkanal::verbinden_ohne_hallo(&ClientVorgabe {
            name,
            erwartet: Erwartet::Unix { uid: self.uid },
            frist: VERBINDEN_FRIST,
            unix_ordner: Some(self.ordner.clone()),
        })
        .map_err(|e| {
            HalterFehler::code(match e.code {
                Code::FalscherServer | Code::ServerUnmessbar => HALTER_UNECHT,
                _ => HALTER_FEHLER,
            })
        })?;
        let id = self.id.fetch_add(1, Ordering::Relaxed);
        o.insert("fassung".into(), json!(1));
        o.insert("id".into(), json!(id));
        o.insert("lauf".into(), json!(self.lauf));
        o.insert("person".into(), json!(self.person));
        let zeile = kanonisch(&Value::Object(o)).map_err(|_| HalterFehler::code(HALTER_FEHLER))?;
        l.write_all(zeile.as_bytes())
            .and_then(|()| l.write_all(b"\n"))
            .map_err(|_| HalterFehler::code(HALTER_FEHLER))?;
        l.lesefrist(Some(HALTER_FRIST));
        let roh = zeile_lesen(&mut l, HALTER_ZEILE_MAX)
            .ok_or_else(|| HalterFehler::code(HALTER_FEHLER))?;
        let v: Value =
            serde_json::from_slice(&roh).map_err(|_| HalterFehler::code(HALTER_FEHLER))?;
        let a = v
            .as_object()
            .filter(|a| a.get("art").and_then(Value::as_str) == Some("antwort"))
            .filter(|a| a.get("id") == Some(&json!(id)))
            .ok_or_else(|| HalterFehler::code(HALTER_FEHLER))?;
        match a.get("ok") {
            Some(Value::Bool(true)) => Ok(a.clone()),
            Some(Value::Bool(false)) => {
                let code = a
                    .get("code")
                    .and_then(Value::as_str)
                    .filter(|c| c.starts_with("halter."))
                    .ok_or_else(|| HalterFehler::code(HALTER_FEHLER))?;
                Err(HalterFehler {
                    code: code.to_owned(),
                    mcp_code: a.get("mcp_code").and_then(Value::as_i64),
                })
            }
            _ => Err(HalterFehler::code(HALTER_FEHLER)),
        }
    }
}

impl Halter for HalterKlient {
    fn liste(&self, server: &str) -> Result<Value, HalterFehler> {
        let mut o = Map::new();
        o.insert("op".into(), json!("mcp.liste"));
        o.insert("server".into(), json!(server));
        let a = self.anfrage(o)?;
        a.get("werkzeuge")
            .filter(|w| w.is_array())
            .cloned()
            .ok_or_else(|| HalterFehler::code(HALTER_FEHLER))
    }

    fn aufruf(
        &self,
        a: &Aufruf,
        vorschau_sha256: &str,
        schein: Option<&Value>,
    ) -> Result<Map<String, Value>, HalterFehler> {
        let mut o = Map::new();
        o.insert("op".into(), json!("mcp.aufruf"));
        o.insert("server".into(), json!(a.server));
        o.insert("werkzeug".into(), json!(a.werkzeug));
        o.insert("argumente".into(), a.argumente.clone());
        o.insert("vorschau_sha256".into(), json!(vorschau_sha256));
        if let Some(s) = schein {
            o.insert("schein".into(), s.clone());
        }
        let antwort = self.anfrage(o)?;
        antwort
            .get("ergebnis")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| HalterFehler::code(HALTER_FEHLER))
    }
}

/// The client of the decision point, kind `hub`.
pub struct StelleKlient {
    ort: StelleOrt,
}

impl StelleKlient {
    /// A client for the point at `ort`.
    #[must_use]
    pub fn neu(ort: StelleOrt) -> Self {
        Self { ort }
    }
}

impl Stelle for StelleKlient {
    fn frage(&self, vorgang: &str, eingabe: Value) -> Result<Map<String, Value>, String> {
        let fehler = || STELLE_FEHLER.to_owned();
        let name = Kennung::neu("stelle-hub").map_err(|_| fehler())?;
        let mut l = peerkanal::verbinden(&ClientVorgabe {
            name,
            erwartet: Erwartet::Unix { uid: self.ort.uid },
            frist: VERBINDEN_FRIST,
            unix_ordner: Some(self.ort.ordner.clone()),
        })
        .map_err(|_| fehler())?;
        let zeile =
            kanonisch(&json!({"eingabe": eingabe, "vorgang": vorgang})).map_err(|_| fehler())?;
        if zeile.len() > STELLE_ZEILE_MAX {
            return Err(fehler());
        }
        l.write_all(zeile.as_bytes())
            .and_then(|()| l.write_all(b"\n"))
            .map_err(|_| fehler())?;
        l.lesefrist(Some(STELLE_FRIST));
        let roh = zeile_lesen(&mut l, STELLE_ZEILE_MAX).ok_or_else(fehler)?;
        let v: Value = serde_json::from_slice(&roh).map_err(|_| fehler())?;
        let a = v.as_object().ok_or_else(fehler)?;
        match a.get("ok") {
            Some(Value::Bool(true)) => Ok(a.clone()),
            Some(Value::Bool(false)) => Err(a
                .get("code")
                .and_then(Value::as_str)
                .filter(|c| c.starts_with("stelle."))
                .map_or_else(fehler, str::to_owned)),
            _ => Err(fehler()),
        }
    }
}
