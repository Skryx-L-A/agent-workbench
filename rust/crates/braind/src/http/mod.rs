//! Part a: the narrow HTTP/1.1 core (contract `braind`, sections 2 and 11). Only `std`; every read with a time limit goes
//! through the crate `frist`.
//!
//! Owned by part a alone. One request per connection, `Connection: close`, no `Transfer-Encoding` in requests, a body
//! only with `Content-Length`. The head is read first; the body is read later and only when the route needs it, so a
//! request without a session never makes the service read an upload.

pub mod json;
pub mod rate;
pub mod server;
pub mod sitzung;

use std::io::{Read, Write};

use crate::Fehlercode;
use crate::typen::grenzen;

/// The methods the service knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Methode {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// `PUT`.
    Put,
    /// `DELETE`.
    Delete,
}

/// A parsed request, before routing. The body is not read yet: `laenge` is the `Content-Length` of the head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anfrage {
    /// The method.
    pub methode: Methode,
    /// The path without the query, percent-decoded per segment.
    pub pfad: Vec<String>,
    /// The query as pairs, percent-decoded in UTF-8, in order.
    pub abfrage: Vec<(String, String)>,
    /// The head fields, names in lower case, in order.
    pub kopf: Vec<(String, String)>,
    /// The announced length of the body (`Content-Length`, 0 without it).
    pub laenge: u64,
    /// The address of the source as the service sees it (for the rate of the sign-in).
    pub quelle: String,
}

impl Anfrage {
    /// The value of a head field (name in lower case); the first one when it stands more than once.
    #[must_use]
    pub fn feld(&self, name: &str) -> Option<&str> {
        self.kopf
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    /// The values of a query key, in order.
    pub fn abfrage_werte<'a>(&'a self, schluessel: &str) -> impl Iterator<Item = &'a str> {
        self.abfrage
            .iter()
            .filter(move |(k, _)| k == schluessel)
            .map(|(_, w)| w.as_str())
    }

    /// The value of the cookie `name`, if the head carries exactly one `Cookie` field with it.
    #[must_use]
    pub fn cookie(&self, name: &str) -> Option<&str> {
        let mut gefunden = None;
        for (n, w) in &self.kopf {
            if n != "cookie" {
                continue;
            }
            for teil in w.split(';') {
                let Some((k, v)) = teil.trim().split_once('=') else {
                    continue;
                };
                if k == name {
                    if gefunden.is_some() {
                        return None;
                    }
                    gefunden = Some(v);
                }
            }
        }
        gefunden
    }

    /// The path as one text with `/` between the segments, for the checks of a path in a room.
    #[must_use]
    pub fn pfad_text(&self) -> String {
        self.pfad.join("/")
    }
}

/// An answer with a fixed length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antwort {
    /// The status.
    pub status: u16,
    /// Extra head fields (`Set-Cookie`, `Location`, `Content-Type` of a file); the fixed fields of section 2.1 come always.
    pub kopf: Vec<(String, String)>,
    /// The body.
    pub koerper: Vec<u8>,
}

impl Antwort {
    /// The answer `{"fehler": "<code>"}` with the status of the code.
    #[must_use]
    pub fn fehler(code: Fehlercode) -> Self {
        Self::fehler_status(code.status(), code)
    }

    /// The answer `{"fehler": "<code>"}` with a status of its own (the 417 of `Expect`, which has no code of its own).
    #[must_use]
    pub fn fehler_status(status: u16, code: Fehlercode) -> Self {
        Self {
            status,
            kopf: vec![("content-type".to_string(), "application/json".to_string())],
            koerper: format!("{{\"fehler\":\"{}\"}}", code.code()).into_bytes(),
        }
    }

    /// A JSON answer.
    #[must_use]
    pub fn json(status: u16, wert: &serde_json::Value) -> Self {
        Self {
            status,
            kopf: vec![("content-type".to_string(), "application/json".to_string())],
            koerper: wert.to_string().into_bytes(),
        }
    }

    /// An answer without a body (204).
    #[must_use]
    pub fn leer(status: u16) -> Self {
        Self {
            status,
            kopf: Vec::new(),
            koerper: Vec::new(),
        }
    }

    /// Adds a head field.
    #[must_use]
    pub fn mit(mut self, name: &str, wert: &str) -> Self {
        self.kopf.push((name.to_string(), wert.to_string()));
        self
    }
}

/// Whether the body of a route is an upload (the larger limit and time of section 2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Koerperart {
    /// JSON or none.
    Json,
    /// The raw body of `PUT /datei/…`.
    Hochladen,
}

impl Koerperart {
    /// The kind of body of a request: only `PUT /datei/<raum>/<pfad>` is an upload.
    #[must_use]
    pub fn von(methode: Methode, pfad: &[String]) -> Self {
        if methode == Methode::Put && pfad.first().is_some_and(|s| s == "datei") {
            Self::Hochladen
        } else {
            Self::Json
        }
    }

    /// The largest body in bytes.
    #[must_use]
    pub fn grenze(self) -> u64 {
        match self {
            Self::Json => grenzen::KOERPER_JSON as u64,
            Self::Hochladen => grenzen::KOERPER_HOCHLADEN as u64,
        }
    }

    /// The seconds the body may take.
    #[must_use]
    pub fn sekunden(self) -> u64 {
        match self {
            Self::Json => grenzen::KOERPER_S,
            Self::Hochladen => grenzen::HOCHLADEN_S,
        }
    }
}

/// Why the head of a request could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesefehler {
    /// The connection ends without an answer: the time of the head ran out, or the other side left (section 2.2).
    Stumm,
    /// The request breaks a rule; the answer has this code. `Some(status)` replaces the status of the code (417).
    Fehler(Fehlercode, Option<u16>),
}

fn schlecht() -> Lesefehler {
    Lesefehler::Fehler(Fehlercode::AnfrageUngueltig, None)
}

/// Reads the head of one request from `strom` within the limits of section 2.2. The stream carries the limit of time
/// (`frist::Strom`). Returns the request and the bytes that came behind the head already.
///
/// # Errors
///
/// [`Lesefehler::Stumm`] when the time ran out or the other side left; else the code and, for 417, the status:
/// [`Fehlercode::ZeileZuLang`], [`Fehlercode::KopfZuGross`], [`Fehlercode::Methode`], [`Fehlercode::AnfrageUngueltig`]
/// (also for `Transfer-Encoding`, `Upgrade`, a second `Content-Length` and a version other than `HTTP/1.1`). The limit of
/// the body is no check of the head: the router answers 413 for an announced length over the limit of its kind, after it
/// knows the session for the line, and reads no byte of such a body.
pub fn lesen_kopf<S: Read>(strom: &mut S) -> Result<(Anfrage, Vec<u8>), Lesefehler> {
    let mut puffer: Vec<u8> = Vec::new();
    let mut stueck = [0_u8; 4096];
    let ende = loop {
        if let Some(p) = puffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
        let zeile_ende = puffer.windows(2).position(|w| w == b"\r\n");
        if zeile_ende.is_none() && puffer.len() > grenzen::ZEILE {
            return Err(Lesefehler::Fehler(Fehlercode::ZeileZuLang, None));
        }
        if puffer.len() > grenzen::KOPF {
            return Err(Lesefehler::Fehler(Fehlercode::KopfZuGross, None));
        }
        let n = match strom.read(&mut stueck) {
            Ok(0) | Err(_) => return Err(Lesefehler::Stumm),
            Ok(n) => n,
        };
        puffer.extend_from_slice(stueck.get(..n).unwrap_or_default());
    };
    if ende + 4 > grenzen::KOPF {
        return Err(Lesefehler::Fehler(Fehlercode::KopfZuGross, None));
    }
    let rest = puffer.split_off(ende + 4);
    puffer.truncate(ende);
    let anfrage = kopf_lesen(&puffer)?;
    Ok((anfrage, rest))
}

/// Parses the head (without the closing empty line).
fn kopf_lesen(roh: &[u8]) -> Result<Anfrage, Lesefehler> {
    let text = std::str::from_utf8(roh).map_err(|_| schlecht())?;
    if text
        .bytes()
        .any(|b| b == 0 || (b < 0x20 && b != b'\r' && b != b'\n' && b != b'\t'))
    {
        return Err(schlecht());
    }
    let mut zeilen = text.split("\r\n");
    let anfragezeile = zeilen.next().unwrap_or_default();
    if anfragezeile.len() > grenzen::ZEILE {
        return Err(Lesefehler::Fehler(Fehlercode::ZeileZuLang, None));
    }
    let mut teile = anfragezeile.split(' ');
    let (Some(methode), Some(ziel), Some(version), None) =
        (teile.next(), teile.next(), teile.next(), teile.next())
    else {
        return Err(schlecht());
    };
    if version != "HTTP/1.1" {
        return Err(schlecht());
    }
    let methode = match methode {
        "GET" => Methode::Get,
        "POST" => Methode::Post,
        "PUT" => Methode::Put,
        "DELETE" => Methode::Delete,
        _ => return Err(Lesefehler::Fehler(Fehlercode::Methode, None)),
    };
    let (pfad, abfrage) = ziel_zerlegen(ziel)?;

    let mut kopf: Vec<(String, String)> = Vec::new();
    for zeile in zeilen {
        if kopf.len() >= grenzen::KOPF_FELDER {
            return Err(Lesefehler::Fehler(Fehlercode::KopfZuGross, None));
        }
        let Some((name, wert)) = zeile.split_once(':') else {
            return Err(schlecht());
        };
        if !feldname_ok(name) {
            return Err(schlecht());
        }
        kopf.push((name.to_ascii_lowercase(), wert.trim().to_string()));
    }
    let mut laenge = 0_u64;
    let mut gesehen = false;
    for (n, w) in &kopf {
        match n.as_str() {
            "transfer-encoding" | "upgrade" => return Err(schlecht()),
            "expect" => {
                return Err(Lesefehler::Fehler(Fehlercode::AnfrageUngueltig, Some(417)));
            }
            "content-length" => {
                if gesehen || w.is_empty() || !w.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(schlecht());
                }
                gesehen = true;
                laenge = w.parse::<u64>().map_err(|_| schlecht())?;
            }
            _ => {}
        }
    }
    Ok(Anfrage {
        methode,
        pfad,
        abfrage,
        kopf,
        laenge,
        quelle: String::new(),
    })
}

fn feldname_ok(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

type Zerlegt = (Vec<String>, Vec<(String, String)>);

/// Splits the request target into decoded path segments and decoded query pairs.
fn ziel_zerlegen(ziel: &str) -> Result<Zerlegt, Lesefehler> {
    let Some(rest) = ziel.strip_prefix('/') else {
        return Err(schlecht());
    };
    let (pfad, abfrage) = match rest.split_once('?') {
        Some((p, a)) => (p, Some(a)),
        None => (rest, None),
    };
    let segmente = if pfad.is_empty() {
        Vec::new()
    } else {
        pfad.split('/')
            .map(|s| prozent_lesen(s, false).ok_or_else(schlecht))
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut paare = Vec::new();
    if let Some(a) = abfrage {
        for teil in a.split('&').filter(|t| !t.is_empty()) {
            let (k, v) = teil.split_once('=').unwrap_or((teil, ""));
            let k = prozent_lesen(k, true).ok_or_else(schlecht)?;
            let v = prozent_lesen(v, true).ok_or_else(schlecht)?;
            paare.push((k, v));
        }
    }
    Ok((segmente, paare))
}

/// Decodes `%XX` (and `+` as a space when `plus`); `None` for a broken escape or bytes that are no UTF-8.
fn prozent_lesen(text: &str, plus: bool) -> Option<String> {
    let b = text.as_bytes();
    let mut aus = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b.get(i)? {
            b'%' => {
                let hi = hex_wert(*b.get(i + 1)?)?;
                let lo = hex_wert(*b.get(i + 2)?)?;
                aus.push(hi * 16 + lo);
                i += 3;
            }
            b'+' if plus => {
                aus.push(b' ');
                i += 1;
            }
            c => {
                aus.push(*c);
                i += 1;
            }
        }
    }
    String::from_utf8(aus).ok().filter(|s| !s.contains('\0'))
}

fn hex_wert(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Reads the body of `anfrage` (`anfrage.laenge` bytes) from `strom`; `rest` is what the read of the head took already.
/// The time of the body (30 s, an upload 300 s) is the limit of the stream; the caller sets it before the call.
///
/// # Errors
///
/// [`Fehlercode::ZeitUeberschritten`] when the time ran out, [`Fehlercode::AnfrageUngueltig`] when the other side left
/// before the whole body came.
pub fn lesen_koerper<S: Read>(
    strom: &mut S,
    laenge: u64,
    rest: &[u8],
) -> Result<Vec<u8>, Fehlercode> {
    let n = usize::try_from(laenge).map_err(|_| Fehlercode::KoerperZuGross)?;
    let mut puffer: Vec<u8> = rest.iter().copied().take(n).collect();
    let mut stueck = vec![0_u8; 65_536];
    while puffer.len() < n {
        let moeglich = (n - puffer.len()).min(stueck.len());
        let ziel = stueck.get_mut(..moeglich).unwrap_or_default();
        match strom.read(ziel) {
            Ok(0) => return Err(Fehlercode::AnfrageUngueltig),
            Ok(g) => puffer.extend_from_slice(ziel.get(..g).unwrap_or_default()),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                return Err(Fehlercode::ZeitUeberschritten);
            }
            Err(_) => return Err(Fehlercode::AnfrageUngueltig),
        }
    }
    Ok(puffer)
}

/// Reads one whole request: the head, then the body with the limit of its kind. Used where there is no stream with a
/// limit of time per step, for example in the tests.
///
/// # Errors
///
/// As [`lesen_kopf`] and [`lesen_koerper`]; a request that is not whole is [`Lesefehler::Stumm`].
pub fn lesen<S: Read>(strom: &mut S) -> Result<(Anfrage, Vec<u8>), Lesefehler> {
    let (anfrage, rest) = lesen_kopf(strom)?;
    let koerper =
        lesen_koerper(strom, anfrage.laenge, &rest).map_err(|c| Lesefehler::Fehler(c, None))?;
    Ok((anfrage, koerper))
}

/// The reason phrase of a status.
fn grund(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Content Too Large",
        414 => "URI Too Long",
        415 => "Unsupported Media Type",
        417 => "Expectation Failed",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

/// The fixed head fields of section 2.1, present on every answer.
const FEST: [(&str, &str); 4] = [
    ("cache-control", "no-store"),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "no-referrer"),
    (
        "content-security-policy",
        "default-src 'none'; frame-ancestors 'none'",
    ),
];

/// The bytes of an answer: status line, the fixed fields of section 2.1, the fields of the answer, `Content-Length`,
/// `Connection: close`, the body. A field of the answer that carries a line break or a zero byte, or that repeats a fixed
/// field, is dropped (no injection of fields).
#[must_use]
pub fn bytes(antwort: &Antwort) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut kopf = format!("HTTP/1.1 {} {}\r\n", antwort.status, grund(antwort.status));
    for (n, w) in FEST {
        let _ = write!(kopf, "{n}: {w}\r\n");
    }
    for (n, w) in &antwort.kopf {
        let n = n.to_ascii_lowercase();
        let sauber = |t: &str| !t.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0);
        if !sauber(&n)
            || !sauber(w)
            || !feldname_ok(&n)
            || FEST.iter().any(|(f, _)| *f == n)
            || n == "content-length"
            || n == "connection"
        {
            continue;
        }
        let _ = write!(kopf, "{n}: {w}\r\n");
    }
    let _ = write!(
        kopf,
        "content-length: {}\r\nconnection: close\r\n\r\n",
        antwort.koerper.len()
    );
    let mut aus = kopf.into_bytes();
    aus.extend_from_slice(&antwort.koerper);
    aus
}

/// Writes an answer with the fixed head fields of section 2.1 and `Connection: close`.
///
/// # Errors
///
/// The error of the stream.
pub fn schreiben<S: Write>(strom: &mut S, antwort: &Antwort) -> std::io::Result<()> {
    strom.write_all(&bytes(antwort))?;
    strom.flush()
}

#[cfg(test)]
mod tests {
    use super::{
        Anfrage, Antwort, Koerperart, Lesefehler, Methode, bytes, lesen, lesen_koerper, lesen_kopf,
    };
    use crate::Fehlercode;
    use crate::typen::grenzen;

    fn kopf(roh: &str) -> Result<Anfrage, Lesefehler> {
        let mut s = roh.as_bytes();
        lesen_kopf(&mut s).map(|(a, _)| a)
    }

    fn fehler(roh: &str) -> Option<(Fehlercode, Option<u16>)> {
        match kopf(roh) {
            Err(Lesefehler::Fehler(c, s)) => Some((c, s)),
            _ => None,
        }
    }

    #[test]
    fn an_error_has_the_contract_form() {
        let a = Antwort::fehler(Fehlercode::NichtGefunden);
        assert_eq!(a.status, 404);
        assert_eq!(a.koerper, br#"{"fehler":"braind.nicht_gefunden"}"#.to_vec());
        let b = Antwort::fehler_status(417, Fehlercode::AnfrageUngueltig);
        assert_eq!(b.status, 417);
    }

    #[test]
    fn reads_a_head_with_path_query_and_fields() {
        let a = kopf("GET /suche/a%20b?q=x+y&k=5&raum=r-1&raum=r-2 HTTP/1.1\r\nHost: x\r\nCookie: a=1; braind_sitzung=zz\r\n\r\n")
            .expect("ok");
        assert_eq!(a.methode, Methode::Get);
        assert_eq!(a.pfad, vec!["suche", "a b"]);
        assert_eq!(a.abfrage_werte("q").collect::<Vec<_>>(), vec!["x y"]);
        assert_eq!(
            a.abfrage_werte("raum").collect::<Vec<_>>(),
            vec!["r-1", "r-2"]
        );
        assert_eq!(a.feld("host"), Some("x"));
        assert_eq!(a.cookie("braind_sitzung"), Some("zz"));
        assert_eq!(a.cookie("fehlt"), None);
        assert_eq!(a.laenge, 0);
    }

    #[test]
    fn root_and_empty_segments() {
        assert_eq!(
            kopf("GET / HTTP/1.1\r\n\r\n").expect("ok").pfad,
            [] as [String; 0]
        );
        let a = kopf("GET /ich/ HTTP/1.1\r\n\r\n").expect("ok");
        assert_eq!(a.pfad, vec!["ich", ""]);
        assert_eq!(a.pfad_text(), "ich/");
    }

    #[test]
    fn a_cookie_that_stands_twice_counts_as_none() {
        let a =
            kopf("GET / HTTP/1.1\r\nCookie: braind_sitzung=a\r\nCookie: braind_sitzung=b\r\n\r\n")
                .expect("ok");
        assert_eq!(a.cookie("braind_sitzung"), None);
    }

    #[test]
    fn refuses_what_section_2_forbids() {
        let bad = Some((Fehlercode::AnfrageUngueltig, None));
        assert_eq!(fehler("GET /x HTTP/1.0\r\n\r\n"), bad);
        assert_eq!(fehler("GET /x\r\n\r\n"), bad);
        assert_eq!(fehler("GET x HTTP/1.1\r\n\r\n"), bad);
        assert_eq!(fehler("GET /%zz HTTP/1.1\r\n\r\n"), bad);
        assert_eq!(fehler("GET /%ff HTTP/1.1\r\n\r\n"), bad);
        assert_eq!(fehler("GET /%00 HTTP/1.1\r\n\r\n"), bad);
        assert_eq!(
            fehler("GET /x HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"),
            bad
        );
        assert_eq!(fehler("GET /x HTTP/1.1\r\nUpgrade: websocket\r\n\r\n"), bad);
        assert_eq!(
            fehler("POST /x HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\n"),
            bad
        );
        assert_eq!(
            fehler("POST /x HTTP/1.1\r\nContent-Length: -1\r\n\r\n"),
            bad
        );
        assert_eq!(fehler("POST /x HTTP/1.1\r\nContent-Length: \r\n\r\n"), bad);
        assert_eq!(fehler("GET /x HTTP/1.1\r\nkeinfeld\r\n\r\n"), bad);
        assert_eq!(fehler("GET /x HTTP/1.1\r\nbad name: 1\r\n\r\n"), bad);
        assert_eq!(
            fehler("GET /x HTTP/1.1\r\nExpect: 100-continue\r\n\r\n"),
            Some((Fehlercode::AnfrageUngueltig, Some(417)))
        );
        assert_eq!(
            fehler("PATCH /x HTTP/1.1\r\n\r\n"),
            Some((Fehlercode::Methode, None))
        );
    }

    #[test]
    fn the_limits_of_section_2_2_hold() {
        use std::fmt::Write as _;
        let lang = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(grenzen::ZEILE));
        assert_eq!(fehler(&lang), Some((Fehlercode::ZeileZuLang, None)));
        let ohne_ende = format!("GET /{}", "a".repeat(grenzen::ZEILE));
        assert_eq!(fehler(&ohne_ende), Some((Fehlercode::ZeileZuLang, None)));
        let genau = format!(
            "GET /{} HTTP/1.1\r\n\r\n",
            "a".repeat(grenzen::ZEILE - "GET / HTTP/1.1".len())
        );
        assert!(kopf(&genau).is_ok());
        let felder = |n: usize| {
            let mut s = String::from("GET /x HTTP/1.1\r\n");
            for i in 0..n {
                let _ = write!(s, "a{i}: 1\r\n");
            }
            s.push_str("\r\n");
            s
        };
        assert!(kopf(&felder(grenzen::KOPF_FELDER)).is_ok());
        assert_eq!(
            fehler(&felder(grenzen::KOPF_FELDER + 1)),
            Some((Fehlercode::KopfZuGross, None))
        );
        let gross = format!(
            "GET /x HTTP/1.1\r\nA: {}\r\nB: {}\r\n\r\n",
            "a".repeat(8000),
            "b".repeat(8500)
        );
        assert_eq!(fehler(&gross), Some((Fehlercode::KopfZuGross, None)));
        let endlos = "a".repeat(grenzen::KOPF + 100);
        assert_eq!(
            fehler(&format!("GET /x HTTP/1.1\r\nA: {endlos}")),
            Some((Fehlercode::KopfZuGross, None))
        );
    }

    #[test]
    fn the_body_limit_depends_on_the_kind() {
        let laenge = |roh: &str| kopf(roh).expect("ok");
        let json = laenge(&format!(
            "POST /notiz/r HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            grenzen::KOERPER_JSON + 1
        ));
        let art = Koerperart::von(json.methode, &json.pfad);
        assert_eq!(art, Koerperart::Json);
        assert_eq!(json.laenge, art.grenze() + 1);
        let datei = laenge(&format!(
            "PUT /datei/r/a.png HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            grenzen::KOERPER_HOCHLADEN
        ));
        let art = Koerperart::von(datei.methode, &datei.pfad);
        assert_eq!(art, Koerperart::Hochladen);
        assert_eq!(datei.laenge, art.grenze());
        assert_eq!(Koerperart::Json.grenze(), 2_097_152);
        assert_eq!(Koerperart::Hochladen.grenze(), 52_428_800);
        // a POST to the path `datei` is no upload
        assert_eq!(
            Koerperart::von(Methode::Post, &["datei".to_string()]),
            Koerperart::Json
        );
        assert_eq!(
            Koerperart::von(Methode::Put, &["datei".to_string()]),
            Koerperart::Hochladen
        );
        assert_eq!(
            Koerperart::von(Methode::Put, &["notiz".to_string()]),
            Koerperart::Json
        );
        assert_eq!(Koerperart::Hochladen.sekunden(), 300);
        assert_eq!(Koerperart::Json.sekunden(), 30);
    }

    #[test]
    fn reads_the_body_with_what_the_head_took() {
        let mut s: &[u8] = b"POST /x HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello";
        let (a, k) = lesen(&mut s).expect("ok");
        assert_eq!(a.laenge, 5);
        assert_eq!(k, b"hello");
        let mut s2: &[u8] = b"llo";
        assert_eq!(lesen_koerper(&mut s2, 5, b"he").expect("ok"), b"hello");
        let mut s3: &[u8] = b"";
        assert_eq!(
            lesen_koerper(&mut s3, 3, b"ab"),
            Err(Fehlercode::AnfrageUngueltig)
        );
        assert_eq!(lesen_koerper(&mut s3, 1, b"abc").expect("ok"), b"a");
    }

    #[test]
    fn a_head_that_stops_early_is_silent() {
        let mut s: &[u8] = b"GET /x HTT";
        assert_eq!(lesen_kopf(&mut s).err(), Some(Lesefehler::Stumm));
    }

    #[test]
    fn an_answer_has_the_fixed_fields_and_no_injection() {
        let a = Antwort::json(200, &serde_json::json!({"a": 1}))
            .mit("set-cookie", "x=1")
            .mit("x-boese", "a\r\nb: c")
            .mit("cache-control", "public")
            .mit("content-length", "9")
            .mit("connection", "keep-alive");
        let t = String::from_utf8(bytes(&a)).expect("utf8");
        assert!(t.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(t.contains("cache-control: no-store\r\n"));
        assert!(t.contains("x-content-type-options: nosniff\r\n"));
        assert!(t.contains("referrer-policy: no-referrer\r\n"));
        assert!(
            t.contains("content-security-policy: default-src 'none'; frame-ancestors 'none'\r\n")
        );
        assert!(t.contains("set-cookie: x=1\r\n"));
        assert!(!t.contains("boese") && !t.contains("public") && !t.contains("keep-alive"));
        assert!(t.contains("content-length: 7\r\nconnection: close\r\n\r\n{\"a\":1}"));
        let fehler = String::from_utf8(bytes(&Antwort::fehler(Fehlercode::Csrf))).expect("utf8");
        assert!(fehler.starts_with("HTTP/1.1 403 Forbidden\r\n"));
        assert!(fehler.contains("content-type: application/json\r\n"));
    }
}
