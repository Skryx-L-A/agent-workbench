//! The lines of the pipe `\\.\pipe\wb-modellweg` (contract 8, section 17a.10, point 5; decision a): the line form of the holder
//! (RFC 8785, LF, at most 33554432 bytes). One connection carries exactly one request: first `dienstteil.sitzung`, then one of
//! four requests without `konto`. The service checks each line itself (B2, point 6, step 3) and sets `konto` from the pipe, never
//! from a line (decision b). Pure; tested against `faelle/dienstteil.json`.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::regeln::Regeln;
use crate::aufruf::{kennung_ok, pfad_ok_windows};
use crate::betriebsart::kopf_einsetzen::{HALTER_VERBOTEN, pfad_sicher};
use crate::json::lies_streng;
use crate::pfad::pfad_feld;

/// The name of the service at the service control manager (17a.10, point 3).
pub const DIENST: &str = "wb-modellweg";
/// The own service account.
pub const DIENSTKONTO: &str = r"NT SERVICE\wb-modellweg";
/// The name of the own pipe, `\\.\pipe\wb-modellweg` (point 4).
pub const PIPE: &str = "wb-modellweg";
/// The name of the pipe of the holder, `\\.\pipe\wb-halter` (17a.9, question 2): fixed, no option.
pub const HALTER_PIPE: &str = "wb-halter";
/// The name of the service of the holder; its SID owns the pipe of the holder.
pub const HALTER_DIENST: &str = "wb-halter";
/// Instances of the own pipe (point 4).
pub const INSTANZEN: u8 = 64;
/// Open connections per SID of a person (decision c).
pub const JE_SID: usize = 32;
/// Largest line in bytes, without its LF (holder contract, section 3).
pub const ZEILE_MAX: usize = 33_554_432;
/// Most characters of `koerper_b64` (point 6, step 3.5).
pub const KOERPER_B64_MAX: usize = 32_156_332;
/// Most bound targets of a session line (point 5).
pub const ZIELE_MAX: usize = 16;
/// Most header names of a request (point 6, step 3.5).
pub const KOPF_MAX: usize = 64;
/// Longest header value (the form of the holder).
pub const WERT_MAX: usize = 8192;
/// Longest folder of the chain in bytes (point 5).
pub const PROTOKOLL_MAX: usize = 1024;
/// Most paths of `modell.suche` (the form of the holder).
pub const SUCHE_MAX: usize = 16;
/// Largest JSON integer that is exact as a double, the largest `id`.
const ID_MAX: u64 = 9_007_199_254_740_991;
/// The op of the session line.
pub const SITZUNG_OP: &str = "dienstteil.sitzung";
/// The keys of the session line, closed (point 5); also `konto` is a foreign key there.
pub const SITZUNG_FELDER: [&str; 8] = [
    "fassung",
    "id",
    "op",
    "pfad_voll",
    "protokoll",
    "route",
    "sitzung",
    "ziele",
];

/// The four requests of the pipe (point 5, table), each with exactly its keys; none has `konto`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `schluessel.vorhanden`, step 3 of the exit.
    Vorhanden,
    /// `modell.aufruf`.
    Aufruf,
    /// `modell.strom`.
    Strom,
    /// `modell.suche` (form only; the search is not built under Windows, OPEN 53).
    Suche,
}

impl Op {
    /// The op of a name, if it is one of the four.
    #[must_use]
    pub fn aus_name(name: &str) -> Option<Self> {
        match name {
            "schluessel.vorhanden" => Some(Self::Vorhanden),
            "modell.aufruf" => Some(Self::Aufruf),
            "modell.strom" => Some(Self::Strom),
            "modell.suche" => Some(Self::Suche),
            _ => None,
        }
    }

    /// The keys of the request, exactly.
    #[must_use]
    pub fn felder(self) -> &'static [&'static str] {
        match self {
            Self::Vorhanden => &["fassung", "id", "op", "ziel"],
            Self::Aufruf => &[
                "abfrage",
                "fassung",
                "id",
                "koerper_b64",
                "kopf",
                "methode",
                "op",
                "pfad",
                "ziel",
            ],
            Self::Strom => &["abfrage", "fassung", "id", "kopf", "op", "pfad", "ziel"],
            Self::Suche => &["fassung", "id", "op", "pfade", "ziel"],
        }
    }

    /// Whether the request writes a line of the service (point 7): `modell.aufruf` and `modell.strom` only.
    #[must_use]
    pub fn schreibt_zeile(self) -> bool {
        matches!(self, Self::Aufruf | Self::Strom)
    }
}

/// The own codes of the service in an error line (point 5, table), each with its fixed reason (section 4 and 17a.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// A line is unreadable, not canonical, not of the closed form, or fails B2.
    TeileWeichenAb,
    /// The folder of the chain does not belong to the SID of the pipe.
    ProtokollFremd,
    /// The service cannot append its line.
    ProtokollFehlt,
    /// Only on `schluessel.vorhanden`: the pipe of the holder is missing.
    HalterFehlt,
    /// Only on `schluessel.vorhanden`: the owner of the pipe of the holder is wrong.
    HalterUnecht,
    /// On every other op: the pipe of the holder is missing, its owner is wrong, or it breaks before the first line.
    HalterFehler,
    /// No line `beginn` (or `antwort`) of the holder within 600 s.
    HalterFrist,
    /// Any other error.
    Intern,
}

impl Code {
    /// Every code, in the order of the table.
    pub const ALLE: [Self; 8] = [
        Self::TeileWeichenAb,
        Self::ProtokollFremd,
        Self::ProtokollFehlt,
        Self::HalterFehlt,
        Self::HalterUnecht,
        Self::HalterFehler,
        Self::HalterFrist,
        Self::Intern,
    ];

    /// The text of the code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::TeileWeichenAb => "mw.teile_weichen_ab",
            Self::ProtokollFremd => "mw.protokoll_fremd",
            Self::ProtokollFehlt => "mw.protokoll_fehlt",
            Self::HalterFehlt => "mw.halter_fehlt",
            Self::HalterUnecht => "mw.halter_unecht",
            Self::HalterFehler => "mw.halter_fehler",
            Self::HalterFrist => "mw.halter_frist",
            Self::Intern => "mw.intern",
        }
    }

    /// The fixed reason, ASCII.
    #[must_use]
    pub fn grund(self) -> &'static str {
        match self {
            Self::TeileWeichenAb => "Teile weichen ab",
            Self::ProtokollFremd => "Protokollordner fremd",
            Self::ProtokollFehlt => "Protokoll nicht schreibbar",
            Self::HalterFehlt => "Halter nicht erreichbar",
            Self::HalterUnecht => "Halter nicht echt",
            Self::HalterFehler => "Halter lehnte ab",
            Self::HalterFrist => "Halter antwortete nicht",
            Self::Intern => "interner Fehler",
        }
    }

    /// The status in operation; for the two codes only of the start (`mw.halter_fehlt`, `mw.halter_unecht`) the exit.
    #[must_use]
    pub fn wert(self) -> u16 {
        match self {
            Self::TeileWeichenAb | Self::HalterFehler | Self::Intern => 502,
            Self::ProtokollFremd | Self::ProtokollFehlt => 503,
            Self::HalterFehlt => 75,
            Self::HalterUnecht => 78,
            Self::HalterFrist => 504,
        }
    }
}

/// Whether `id` has the form of the holder: a name of [`kennung_ok`] or an integer from 0 to 2^53 - 1.
#[must_use]
pub fn id_ok(id: &Value) -> bool {
    match id {
        Value::String(s) => kennung_ok(s),
        Value::Number(n) => n.as_u64().is_some_and(|n| n <= ID_MAX),
        _ => false,
    }
}

fn kanonisch(v: &Value) -> Option<String> {
    formate::kette::kanonisch(v).ok()
}

/// An own error line: `{"art":"antwort","code":…,"fassung":1,"grund":…,"id":…,"ok":false}` without LF. `id` is `null` when
/// the read line had none of the form ([`id_ok`]) or was unreadable.
#[must_use]
pub fn fehlerzeile(code: Code, id: Option<&Value>) -> String {
    let id = id.filter(|i| id_ok(i)).cloned().unwrap_or(Value::Null);
    let v = json!({"art": "antwort", "code": code.code(), "fassung": 1, "grund": code.grund(), "id": id, "ok": false});
    // the values are strings, small integers and literals: RFC 8785 always has a form for them
    kanonisch(&v).unwrap_or_default()
}

/// The answer to a valid session line: `{"art":"antwort","fassung":1,"id":…,"ok":true}` without LF.
#[must_use]
pub fn okzeile(id: &Value) -> String {
    kanonisch(&json!({"art": "antwort", "fassung": 1, "id": id, "ok": true})).unwrap_or_default()
}

/// A line of the pipe as an object: at most [`ZEILE_MAX`] bytes, strict JSON (no duplicate key), an object, and its bytes are
/// exactly RFC 8785. `None` for anything else.
#[must_use]
pub fn lies(zeile: &[u8]) -> Option<Map<String, Value>> {
    if zeile.len() > ZEILE_MAX {
        return None;
    }
    let v = lies_streng(zeile)?;
    if kanonisch(&v)?.as_bytes() != zeile {
        return None;
    }
    match v {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

fn schluessel_genau(v: &Map<String, Value>, felder: &[&str]) -> bool {
    v.len() == felder.len() && felder.iter().all(|f| v.contains_key(*f))
}

/// A DNS host of the zielliste form (lower case, at least two labels, each of 1 to 63 characters, no `-` at either end, at
/// most 253 characters).
#[must_use]
pub fn host_dns(h: &str) -> bool {
    let teile: Vec<&str> = h.split('.').collect();
    (1..=253).contains(&h.len())
        && teile.len() >= 2
        && teile.iter().all(|t| {
            (1..=63).contains(&t.len())
                && t.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                && !t.starts_with('-')
                && !t.ends_with('-')
        })
}

/// The session line after its check: everything the line of the service needs from the exit (point 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitzung {
    /// The `id` of the line.
    pub id: Value,
    /// `pfad_voll` of the call.
    pub pfad_voll: bool,
    /// The absolute folder of the chain of the session, Windows form.
    pub protokoll: String,
    /// The route of the call.
    pub route: String,
    /// The session of the call.
    pub sitzung: String,
    /// Each bound target (`halter_ziel`) to its name in the zielliste.
    pub ziele: BTreeMap<String, String>,
}

/// Reads and checks the first line (point 5, step 1): readable, canonical, the closed form with exactly its eight keys
/// (`konto` is a foreign key), `fassung` 1, `id`, `sitzung` and `route` of the name form, `protokoll` in the form of
/// `winsys::windows_pfad` with at most 1024 bytes, 1 to 16 targets of the host form to names. The owner of the folder is checked
/// by the caller ([`super::verbindung`]).
///
/// # Errors
/// The `id` of the line for the error line (`None` when the line is unreadable).
pub fn sitzung_lesen(zeile: &[u8]) -> Result<Sitzung, Option<Value>> {
    let Some(v) = lies(zeile) else {
        return Err(None);
    };
    let id = v.get("id").cloned();
    let text = |k: &str| v.get(k).and_then(Value::as_str);
    let gut = v.get("op").and_then(Value::as_str) == Some(SITZUNG_OP)
        && schluessel_genau(&v, &SITZUNG_FELDER)
        && v.get("fassung") == Some(&json!(1))
        && id.as_ref().is_some_and(id_ok)
        && text("sitzung").is_some_and(kennung_ok)
        && text("route").is_some_and(kennung_ok)
        && v.get("pfad_voll").is_some_and(Value::is_boolean)
        && text("protokoll").is_some_and(|p| pfad_ok_windows(p, PROTOKOLL_MAX));
    let ziele = v.get("ziele").and_then(Value::as_object);
    let ziele_gut = ziele.is_some_and(|z| {
        (1..=ZIELE_MAX).contains(&z.len())
            && z.iter()
                .all(|(h, n)| host_dns(h) && n.as_str().is_some_and(kennung_ok))
    });
    match (gut && ziele_gut, ziele) {
        (true, Some(z)) => Ok(Sitzung {
            id: id.unwrap_or(Value::Null),
            pfad_voll: v.get("pfad_voll").and_then(Value::as_bool) == Some(true),
            protokoll: text("protokoll").unwrap_or_default().to_owned(),
            route: text("route").unwrap_or_default().to_owned(),
            sitzung: text("sitzung").unwrap_or_default().to_owned(),
            ziele: z
                .iter()
                .map(|(h, n)| (h.clone(), n.as_str().unwrap_or_default().to_owned()))
                .collect(),
        }),
        _ => Err(id),
    }
}

/// A request after B2: the line to the holder (with `konto` from the pipe, RFC 8785, without LF) and what the line of the
/// service needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anfrage {
    /// The op.
    pub op: Op,
    /// The read request (without `konto`).
    pub wert: Map<String, Value>,
    /// The rule of `halter.json` that fitted (`modell.aufruf` and `modell.strom`), its path only.
    pub regel: Option<String>,
    /// The line to the holder.
    pub an_halter: String,
}

/// A refusal after B2: always [`Code::TeileWeichenAb`]; `wert` is the read line where it was readable, for the `id` of the
/// error line and the fields of the line of the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abgelehnt {
    /// The read line, `None` when it was unreadable.
    pub wert: Option<Map<String, Value>>,
}

fn abfrage_ok(a: &Value) -> bool {
    match a {
        Value::Null => true,
        Value::String(s) => {
            (1..=1024).contains(&s.len())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._~!$&'()*+,;=:@/?%-".contains(&c))
        }
        _ => false,
    }
}

fn halter_pfad(p: &str) -> bool {
    p.starts_with('/')
        && p.len() <= 512
        && p.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~/-".contains(&c))
}

/// The name form of a header: `^[a-z0-9-]{1,64}$`.
#[must_use]
pub fn kopf_name(k: &str) -> bool {
    (1..=64).contains(&k.len())
        && k.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn kopf_wert(w: &Value) -> bool {
    w.as_str()
        .is_some_and(|s| s.len() <= WERT_MAX && s.bytes().all(|c| (0x20..=0x7e).contains(&c)))
}

/// Base64 with padding: groups of four of `A-Za-z0-9+/`, `=` only in the last group as `xx==` or `xxx=`; empty is valid.
#[must_use]
pub fn base64_form(s: &str) -> bool {
    let b = s.as_bytes();
    if !b.len().is_multiple_of(4) {
        return false;
    }
    let zeichen = |c: &u8| c.is_ascii_alphanumeric() || *c == b'+' || *c == b'/';
    let gleich = b.iter().rev().take_while(|c| **c == b'=').count();
    gleich <= 2 && b[..b.len() - gleich].iter().all(zeichen)
}

fn suche_pfad(p: &Value) -> bool {
    p.as_str().is_some_and(|p| {
        p.encode_utf16().count() <= 4096
            && p.starts_with('/')
            && !p.chars().any(|c| c < '\u{20}')
            && !p.split('/').any(|t| t == "." || t == "..")
    })
}

/// Point 6, step 3: the request after the session line, in this order; the first error is [`Abgelehnt`]:
/// 1. readable, canonical; 2. no key `konto`; 3. a known op with exactly its keys, `fassung` 1, `id` of the form;
/// 4. `ziel` in `ziele` of the session line and in `halter.json`; 5. for `modell.aufruf` and `modell.strom` the method (`GET` or
///    `POST`, the stream `GET`), the path of the holder form, `abfrage`, `kopf` (at most 64 names of the form, values printable),
///    `koerper_b64`, then none of the 31 forbidden names, a safe path and a rule of the target; for `modell.suche` the form of
///    `pfade`.
///
/// Then step 4: `konto` is `sid`, the SID the pipe measured, and the line is canonical again.
///
/// # Errors
/// [`Abgelehnt`].
pub fn anfrage_pruefen(
    zeile: &[u8],
    s: &Sitzung,
    regeln: &Regeln,
    sid: &str,
) -> Result<Anfrage, Abgelehnt> {
    let Some(v) = lies(zeile) else {
        return Err(Abgelehnt { wert: None });
    };
    match pruefen(&v, s, regeln) {
        Some((op, regel)) => {
            let mut an = v.clone();
            an.insert("konto".to_owned(), Value::String(sid.to_owned()));
            match kanonisch(&Value::Object(an)) {
                Some(an_halter) => Ok(Anfrage {
                    op,
                    wert: v,
                    regel,
                    an_halter,
                }),
                None => Err(Abgelehnt { wert: Some(v) }),
            }
        }
        None => Err(Abgelehnt { wert: Some(v) }),
    }
}

/// The checks of [`anfrage_pruefen`] on a read line: the op and the rule that fitted, `None` for a refusal.
fn pruefen(v: &Map<String, Value>, s: &Sitzung, regeln: &Regeln) -> Option<(Op, Option<String>)> {
    if v.contains_key("konto") {
        return None;
    }
    let op = Op::aus_name(v.get("op")?.as_str()?)?;
    if !schluessel_genau(v, op.felder())
        || v.get("fassung") != Some(&json!(1))
        || !v.get("id").is_some_and(id_ok)
    {
        return None;
    }
    let ziel = v.get("ziel")?.as_str()?;
    if !s.ziele.contains_key(ziel) || !regeln.kennt(ziel) {
        return None;
    }
    match op {
        Op::Aufruf | Op::Strom => {
            let methode = if op == Op::Strom {
                "GET"
            } else {
                v.get("methode")?.as_str()?
            };
            let pfad = v.get("pfad")?.as_str()?;
            if !matches!(methode, "GET" | "POST")
                || !halter_pfad(pfad)
                || !abfrage_ok(v.get("abfrage")?)
            {
                return None;
            }
            let kopf = v.get("kopf")?.as_object()?;
            if kopf.len() > KOPF_MAX || !kopf.iter().all(|(k, w)| kopf_name(k) && kopf_wert(w)) {
                return None;
            }
            if op == Op::Aufruf {
                let k = v.get("koerper_b64")?.as_str()?;
                if k.len() > KOERPER_B64_MAX || !base64_form(k) {
                    return None;
                }
            }
            if kopf.keys().any(|k| HALTER_VERBOTEN.contains(&k.as_str())) || !pfad_sicher(pfad) {
                return None;
            }
            let regel = regeln.regel(ziel, methode, pfad)?;
            Some((op, Some(regel.to_owned())))
        }
        Op::Suche => {
            let pfade = v.get("pfade")?.as_array()?;
            ((1..=SUCHE_MAX).contains(&pfade.len()) && pfade.iter().all(suche_pfad))
                .then_some((op, None))
        }
        Op::Vorhanden => Some((op, None)),
    }
}

/// The seven methods of the line (section 8).
const METHODEN: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
/// `kopf` of the line for a bound target on the holder path (section 13.4).
pub const KOPF_GEBUNDEN: &str = "halter";

/// The fields of the line the service writes (point 7), before the chain and the time are added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeileDienstteil {
    /// `abgelehnt` or `ziel_fehler`.
    pub ergebnis: &'static str,
    /// The code.
    pub grund: &'static str,
    /// The status the exit answers.
    pub status: u16,
    /// The name from `ziele`, `None` when `ziel` is not in `ziele`.
    pub ziel: Option<String>,
    /// The key in `ziele` (the host), `None` like `ziel`.
    pub host: Option<String>,
    /// The method of the request if it is one of the seven; the stream is `GET`.
    pub methode: Option<String>,
    /// The path of the rule of `halter.json`.
    pub pfadregel: Option<String>,
    /// `halter`, or `None` for a refusal.
    pub kopf: Option<&'static str>,
    /// The limited path (section 8), only for a refusal and for `GET`.
    pub pfad: Option<String>,
}

/// The fields of the line of the service for the request `v` (point 7); `None` when the request writes no line (unreadable,
/// `schluessel.vorhanden`, `modell.suche`, any other op).
#[must_use]
pub fn zeile(
    s: &Sitzung,
    v: Option<&Map<String, Value>>,
    regel: Option<&str>,
    ergebnis: &'static str,
    code: &'static str,
    status: u16,
) -> Option<ZeileDienstteil> {
    let v = v?;
    let op = v.get("op").and_then(Value::as_str).and_then(Op::aus_name)?;
    if !op.schreibt_zeile() {
        return None;
    }
    let host = v
        .get("ziel")
        .and_then(Value::as_str)
        .filter(|z| s.ziele.contains_key(*z));
    let methode = if op == Op::Strom {
        Some("GET".to_owned())
    } else {
        v.get("methode")
            .and_then(Value::as_str)
            .filter(|m| METHODEN.contains(m))
            .map(str::to_owned)
    };
    let pfad = v
        .get("pfad")
        .and_then(Value::as_str)
        .map(|p| pfad_feld(p, s.pfad_voll))
        .filter(|_| ergebnis == "abgelehnt" || methode.as_deref() == Some("GET"));
    Some(ZeileDienstteil {
        ergebnis,
        grund: code,
        status,
        ziel: host.map(|h| s.ziele[h].clone()),
        host: host.map(str::to_owned),
        methode,
        pfadregel: regel.map(str::to_owned),
        kopf: (ergebnis != "abgelehnt").then_some(KOPF_GEBUNDEN),
        pfad,
    })
}

/// A code of the holder before `beginn` to the code and status of the line of the service (point 7; section 5.1):
/// `halter.kein_schluessel` and `halter.vertreter` 503 `mw.halter_kein_schluessel`, `halter.ziel_komprimiert` 502
/// `mw.antwort_komprimiert`, every other 502 `mw.halter_fehler`.
#[must_use]
pub fn halter_abbild(code: &str) -> (&'static str, u16) {
    match code {
        "halter.kein_schluessel" | "halter.vertreter" => ("mw.halter_kein_schluessel", 503),
        "halter.ziel_komprimiert" => ("mw.antwort_komprimiert", 502),
        _ => ("mw.halter_fehler", 502),
    }
}

/// A line of the exit in the stream after `beginn` with 101 (point 6, step 6): readable, `strom.teil` or `strom.ende`, the
/// same `id` as the request, no `konto`. Every other line breaks both ways.
#[must_use]
pub fn strom_zeile_ok(zeile: &[u8], id: &Value) -> bool {
    lies(zeile).is_some_and(|w| {
        matches!(
            w.get("op").and_then(Value::as_str),
            Some("strom.teil" | "strom.ende")
        ) && w.get("id") == Some(id)
            && !w.contains_key("konto")
    })
}

/// What the service reads from a line of the holder to steer the way; the bytes themselves go on unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Halterzeile {
    /// `art`: `antwort`, `beginn`, `teil` or `ende`.
    pub art: String,
    /// `ok`, where the line has it.
    pub ok: Option<bool>,
    /// `code` of an error line.
    pub code: Option<String>,
    /// `status` of `beginn`.
    pub status: Option<u64>,
}

impl Halterzeile {
    /// The steering fields of a line of the holder; `None` for a line that is no JSON object with a text `art`.
    #[must_use]
    pub fn lies(zeile: &[u8]) -> Option<Self> {
        let v = lies_streng(zeile)?;
        let o = v.as_object()?;
        Some(Self {
            art: o.get("art")?.as_str()?.to_owned(),
            ok: o.get("ok").and_then(Value::as_bool),
            code: o.get("code").and_then(Value::as_str).map(str::to_owned),
            status: o.get("status").and_then(Value::as_u64),
        })
    }

    /// Whether this is the last line of an answer: `antwort` or `ende`.
    #[must_use]
    pub fn letzte(&self) -> bool {
        self.art == "antwort" || self.art == "ende"
    }

    /// Whether this is an error before `beginn` (point 7): `ok` false in a line other than `beginn`.
    #[must_use]
    pub fn fehler_vor_beginn(&self) -> bool {
        self.ok == Some(false) && self.art != "beginn"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_wie_der_halter() {
        for gut in ["", "AA==", "AAA=", "AAAA", "e30=", "gQA=", "ab+/"] {
            assert!(base64_form(gut), "{gut}");
        }
        for schlecht in ["abc", "A===", "=AAA", "AA=A", "AA-_", "AAAAA", "A"] {
            assert!(!base64_form(schlecht), "{schlecht}");
        }
    }

    #[test]
    fn host_und_kopfname() {
        assert!(host_dns("api.github.com"));
        for h in ["localhost", "a..b", "-a.b", "a-.b", "A.b", "a.b-"] {
            assert!(!host_dns(h), "{h}");
        }
        assert!(kopf_name("x-initiator"));
        assert!(!kopf_name("Content-Type"));
        assert!(!kopf_name(""));
        assert!(!kopf_name(&"a".repeat(65)));
    }

    #[test]
    fn id_form() {
        assert!(id_ok(&json!(0)));
        assert!(id_ok(&json!(9_007_199_254_740_991_u64)));
        assert!(!id_ok(&json!(9_007_199_254_740_992_u64)));
        assert!(!id_ok(&json!(-1)));
        assert!(!id_ok(&json!(1.5)));
        assert!(id_ok(&json!("a-1")));
        assert!(!id_ok(&json!("A")));
        assert!(!id_ok(&Value::Null));
    }

    #[test]
    fn lies_nur_kanonisch() {
        assert!(lies(br#"{"a":1}"#).is_some());
        assert!(lies(br#"{"a": 1}"#).is_none());
        assert!(lies(br#"{"b":1,"a":2}"#).is_none());
        assert!(lies(b"[]").is_none());
        assert!(lies(br#"{"a":1,"a":1}"#).is_none());
    }

    #[test]
    fn codes_und_werte() {
        assert_eq!(
            fehlerzeile(Code::HalterFrist, Some(&json!(1))),
            r#"{"art":"antwort","code":"mw.halter_frist","fassung":1,"grund":"Halter antwortete nicht","id":1,"ok":false}"#
        );
        assert_eq!(
            fehlerzeile(Code::Intern, Some(&json!(-1))),
            r#"{"art":"antwort","code":"mw.intern","fassung":1,"grund":"interner Fehler","id":null,"ok":false}"#
        );
        assert_eq!(
            okzeile(&json!(0)),
            r#"{"art":"antwort","fassung":1,"id":0,"ok":true}"#
        );
        assert_eq!(
            halter_abbild("halter.pfad_verboten"),
            ("mw.halter_fehler", 502)
        );
    }

    #[test]
    fn halterzeile_steuert() {
        let z = Halterzeile::lies(br#"{"art":"beginn","fassung":1,"id":1,"kopf":{},"status":101}"#)
            .expect("lesbar");
        assert_eq!(
            (z.letzte(), z.fehler_vor_beginn(), z.status),
            (false, false, Some(101))
        );
        let z =
            Halterzeile::lies(br#"{"art":"ende","code":"halter.x","ok":false}"#).expect("lesbar");
        assert!(z.letzte() && z.fehler_vor_beginn());
        assert!(Halterzeile::lies(b"{").is_none());
        assert!(Halterzeile::lies(br#"{"art":1}"#).is_none());
    }

    #[test]
    fn fehler_vor_beginn_braucht_beides() {
        let fehler = |z: &[u8]| Halterzeile::lies(z).expect("lesbar").fehler_vor_beginn();
        assert!(fehler(br#"{"art":"antwort","ok":false}"#));
        // only `ok` false is missing
        assert!(!fehler(br#"{"art":"antwort","ok":true}"#));
        assert!(!fehler(br#"{"art":"teil"}"#));
        // only the kind is `beginn`
        assert!(!fehler(br#"{"art":"beginn","ok":false}"#));
    }

    const ZIEL: &str = "api.individual.githubcopilot.com";
    /// In the session line, not in `halter.json`.
    const NUR_SITZUNG: &str = "nur.sitzung.example";
    const PROTOKOLL: &str = r"C:\Users\person-a\AppData\Local\werkbank\sitzungen\s-1\protokoll";

    fn sitzung() -> Sitzung {
        Sitzung {
            id: json!(0),
            pfad_voll: false,
            protokoll: PROTOKOLL.to_owned(),
            route: "r-1".to_owned(),
            sitzung: "s-1".to_owned(),
            ziele: BTreeMap::from([
                (ZIEL.to_owned(), "plan".to_owned()),
                (NUR_SITZUNG.to_owned(), "fremd".to_owned()),
            ]),
        }
    }

    /// `PUT` has a rule, so only the check of the method refuses it.
    fn regeln() -> Regeln {
        let r = ["GET /*", "POST /*", "PUT /*"].map(str::to_owned).to_vec();
        Regeln::aus(&BTreeMap::from([(ZIEL.to_owned(), r)]), &[])
    }

    fn objekt(v: Value) -> Map<String, Value> {
        let Value::Object(o) = v else {
            panic!("Objekt")
        };
        o
    }

    fn aufruf() -> Map<String, Value> {
        objekt(
            json!({"abfrage": null, "fassung": 1, "id": 1, "koerper_b64": "", "kopf": {}, "methode": "GET",
            "op": "modell.aufruf", "pfad": "/models", "ziel": ZIEL}),
        )
    }

    fn strom() -> Map<String, Value> {
        objekt(
            json!({"abfrage": null, "fassung": 1, "id": 1, "kopf": {}, "op": "modell.strom", "pfad": "/responses",
            "ziel": ZIEL}),
        )
    }

    fn vorhanden() -> Map<String, Value> {
        objekt(json!({"fassung": 1, "id": 1, "op": "schluessel.vorhanden", "ziel": ZIEL}))
    }

    fn suche(pfade: &Value) -> Map<String, Value> {
        objekt(json!({"fassung": 1, "id": 1, "op": "modell.suche", "pfade": pfade, "ziel": ZIEL}))
    }

    fn mit(mut v: Map<String, Value>, k: &str, w: Value) -> Map<String, Value> {
        v.insert(k.to_owned(), w);
        v
    }

    fn geht(v: &Map<String, Value>) -> bool {
        pruefen(v, &sitzung(), &regeln()).is_some()
    }

    #[test]
    fn die_vier_anfragen_gehen() {
        assert_eq!(
            pruefen(&aufruf(), &sitzung(), &regeln()),
            Some((Op::Aufruf, Some("/*".to_owned())))
        );
        assert!(geht(&strom()));
        assert!(geht(&mit(aufruf(), "methode", json!("POST"))));
        assert_eq!(
            pruefen(&vorhanden(), &sitzung(), &regeln()),
            Some((Op::Vorhanden, None))
        );
        assert_eq!(
            pruefen(&suche(&json!(["/a"])), &sitzung(), &regeln()),
            Some((Op::Suche, None))
        );
    }

    #[test]
    fn je_teil_der_form_allein_lehnt_ab() {
        for v in [aufruf(), strom(), vorhanden()] {
            // only the keys
            assert!(!geht(&mit(v.clone(), "zusatz", json!(1))));
            // only `fassung`
            assert!(!geht(&mit(v.clone(), "fassung", json!(2))));
            // only `id`
            assert!(!geht(&mit(v.clone(), "id", json!(-1))));
            assert!(!geht(&mit(v, "konto", json!("S-1-5-21-1-2-3-4"))));
        }
    }

    #[test]
    fn ziel_muss_auch_im_halter_stehen() {
        // in `ziele` of the session, but not in `halter.json`: also the two requests without a rule are refused
        assert!(!geht(&mit(vorhanden(), "ziel", json!(NUR_SITZUNG))));
        assert!(!geht(&mit(
            suche(&json!(["/a"])),
            "ziel",
            json!(NUR_SITZUNG)
        )));
        // in `halter.json` only is not enough either
        let r = Regeln::aus(
            &BTreeMap::from([("x.example".to_owned(), vec!["GET /*".to_owned()])]),
            &[],
        );
        let v = mit(vorhanden(), "ziel", json!("x.example"));
        assert!(pruefen(&v, &sitzung(), &r).is_none());
    }

    #[test]
    fn je_teil_von_aufruf_und_strom_allein_lehnt_ab() {
        for v in [aufruf(), strom()] {
            // only the path: too long, without `/` at the start, a foreign byte; the rule `/*` would fit each
            let lang = format!("/{}", "a".repeat(600));
            for p in [lang.as_str(), "models", "/a b"] {
                assert!(!geht(&mit(v.clone(), "pfad", json!(p))), "{p}");
            }
            // only `abfrage`
            for a in [json!(""), json!(1), json!("a b")] {
                assert!(!geht(&mit(v.clone(), "abfrage", a.clone())), "{a}");
            }
            assert!(geht(&mit(v.clone(), "abfrage", json!("a=1&b=%20"))));
            // only a header: its value
            assert!(!geht(&mit(v.clone(), "kopf", json!({"x-a": "a\tb"}))));
            assert!(!geht(&mit(v.clone(), "kopf", json!({"x-a": 1}))));
            assert!(geht(&mit(v.clone(), "kopf", json!({"x-a": "a b"}))));
            // only a forbidden header name
            assert!(!geht(&mit(v, "kopf", json!({"authorization": "x"}))));
        }
        // only the method: `PUT` has a rule
        assert!(!geht(&mit(aufruf(), "methode", json!("PUT"))));
    }

    #[test]
    fn hoechstens_64_koepfe() {
        let kopf = |n: usize| -> Value {
            Value::Object((0..n).map(|i| (format!("x-{i}"), json!("w"))).collect())
        };
        for v in [aufruf(), strom()] {
            assert!(geht(&mit(v.clone(), "kopf", kopf(KOPF_MAX))));
            assert!(!geht(&mit(v, "kopf", kopf(KOPF_MAX + 1))));
        }
    }

    #[test]
    fn koerper_bis_zur_grenze() {
        assert_eq!(KOERPER_B64_MAX % 4, 0);
        let k = |n: usize| json!("A".repeat(n));
        assert!(geht(&mit(aufruf(), "koerper_b64", k(KOERPER_B64_MAX))));
        // still base64, only longer
        assert!(!geht(&mit(aufruf(), "koerper_b64", k(KOERPER_B64_MAX + 4))));
    }

    #[test]
    fn suche_mit_1_bis_16_pfaden() {
        let pfade = |n: usize| json!((0..n).map(|i| format!("/p{i}")).collect::<Vec<_>>());
        assert!(geht(&suche(&pfade(SUCHE_MAX))));
        assert!(!geht(&suche(&pfade(SUCHE_MAX + 1))));
        assert!(!geht(&suche(&json!([]))));
        // only one path is of the wrong form
        assert!(!geht(&suche(&json!(["/a", "b"]))));
    }

    #[test]
    fn pfad_der_suche() {
        let gut = |p: Value| suche_pfad(&p);
        assert!(gut(json!("/a b/c")));
        assert!(gut(json!(format!("/{}", "a".repeat(4095)))));
        assert!(gut(json!("/a/.b/..c")));
        assert!(!gut(json!(1)));
        // each part alone
        assert!(!gut(json!(format!("/{}", "a".repeat(4096)))));
        assert!(!gut(json!("a/b")));
        assert!(!gut(json!("/a\u{1}")));
        assert!(!gut(json!("/a\u{1f}")));
        assert!(!gut(json!("/a/./b")));
        assert!(!gut(json!("/a/../b")));
    }

    #[test]
    fn abfrage_pfad_und_kopfwert_an_der_grenze() {
        assert!(abfrage_ok(&Value::Null));
        assert!(abfrage_ok(&json!("a".repeat(1024))));
        assert!(!abfrage_ok(&json!("a".repeat(1025))));
        assert!(!abfrage_ok(&json!("")));
        assert!(!abfrage_ok(&json!("a#b")));
        assert!(!abfrage_ok(&json!(true)));
        assert!(halter_pfad(&format!("/{}", "a".repeat(511))));
        assert!(!halter_pfad(&format!("/{}", "a".repeat(512))));
        assert!(!halter_pfad("a/b"));
        assert!(!halter_pfad("/a%b"));
        assert!(kopf_wert(&json!("a".repeat(WERT_MAX))));
        assert!(kopf_wert(&json!("")));
        assert!(!kopf_wert(&json!("a".repeat(WERT_MAX + 1))));
        assert!(!kopf_wert(&json!("\u{7f}")));
        assert!(!kopf_wert(&Value::Null));
    }

    #[test]
    fn host_mit_ziffer_und_strich() {
        assert!(host_dns("a-1.example"));
        assert!(host_dns("1.2"));
    }

    fn sitzungszeile(ziele: &Value) -> Vec<u8> {
        let v = json!({"fassung": 1, "id": 0, "op": SITZUNG_OP, "pfad_voll": false, "protokoll": PROTOKOLL,
            "route": "r-1", "sitzung": "s-1", "ziele": ziele});
        kanonisch(&v).expect("kanonisch").into_bytes()
    }

    #[test]
    fn jedes_ziel_braucht_host_und_namen() {
        let s =
            sitzung_lesen(&sitzungszeile(&json!({"api.github.com": "github-api"}))).expect("gut");
        assert_eq!(s.ziele["api.github.com"], "github-api");
        // only the name
        assert_eq!(
            sitzung_lesen(&sitzungszeile(&json!({"api.github.com": "A"}))),
            Err(Some(json!(0)))
        );
        // only the host
        assert_eq!(
            sitzung_lesen(&sitzungszeile(&json!({"localhost": "github-api"}))),
            Err(Some(json!(0)))
        );
    }

    #[test]
    fn zeile_bis_zur_grenze() {
        // `{"a":"…"}` has eight bytes around the text
        let zeile = |n: usize| format!(r#"{{"a":"{}"}}"#, "x".repeat(n - 8)).into_bytes();
        assert!(lies(&zeile(ZEILE_MAX)).is_some());
        assert!(lies(&zeile(ZEILE_MAX + 1)).is_none());
    }
}
