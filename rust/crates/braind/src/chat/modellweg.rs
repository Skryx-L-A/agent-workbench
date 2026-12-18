//! Part c: the start of the model path of one route and the calls through its socket (contract `braind`, section 8.1,
//! contract `modellweg`).
//!
//! The model path is a process of its own, started per route with the session key `braind-<route>`. It speaks HTTP/1.1 on a
//! Unix socket and forwards `POST /v1/chat/completions` to the target of its route; it alone knows the key of the target and
//! it alone knows the model: the field `model` of every request must equal its `--modell`. The service never names another
//! target, another route or another model.

use std::ffi::OsString;
#[cfg(unix)]
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::Value;

use super::Modellweg;
use crate::Fehlercode;
use crate::suche::prozess::{bereit, ist_schluessel, kind_beenden};

/// Seconds until the model path reports readiness.
const BEREIT_S: u64 = 10;
/// Seconds one call may take, from the connect to the end of the answer.
#[cfg(unix)]
const AUFRUF_S: u64 = 120;
/// Bytes of an answer at most; the model path itself refuses a request body above 32 MiB.
#[cfg(unix)]
const ANTWORT_MAX: u64 = 32 * 1024 * 1024;

/// Everything the start of the model path of one route needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Modellstart {
    /// The program of the model path (under Linux the program of the package with the group rights).
    pub programm: PathBuf,
    /// The socket, in a folder of mode 0700 outside of every enclosure.
    pub socket: PathBuf,
    /// The route of the registry.
    pub route: String,
    /// The folder of the protocol.
    pub protokoll: PathBuf,
    /// The mode of operation: `openai-lokal` for a local route, for a cloud route the mode that contract 7 names.
    pub betriebsart: String,
    /// The options of the mode of operation after the common ones (`--ziel`, `--modell`, `--schluessel-datei`, …).
    pub zusatz: Vec<OsString>,
}

impl Modellstart {
    /// The start of a local route (`openai-lokal`): the base of the target, the model and the file of the key.
    #[must_use]
    pub fn openai_lokal(
        programm: PathBuf,
        socket: PathBuf,
        route: &str,
        protokoll: PathBuf,
        ziel: &str,
        modell: &str,
        schluessel_datei: PathBuf,
    ) -> Self {
        Self {
            programm,
            socket,
            route: route.to_owned(),
            protokoll,
            betriebsart: "openai-lokal".to_owned(),
            zusatz: vec![
                "--ziel".into(),
                ziel.into(),
                "--modell".into(),
                modell.into(),
                "--schluessel-datei".into(),
                schluessel_datei.into_os_string(),
            ],
        }
    }

    /// The session key of the path: `braind-<route>`; `None` when it would not have the form of a key.
    #[must_use]
    pub fn sitzung(&self) -> Option<String> {
        let s = format!("braind-{}", self.route);
        (ist_schluessel(&self.route) && ist_schluessel(&s)).then_some(s)
    }

    /// The arguments after the program, in the order of the contract; `None` when route or session key are no keys.
    #[must_use]
    pub fn argumente(&self) -> Option<Vec<OsString>> {
        let mut a: Vec<OsString> = vec![
            "--betriebsart".into(),
            (&self.betriebsart).into(),
            "--socket".into(),
            self.socket.clone().into_os_string(),
            "--socket-rechte".into(),
            "0600".into(),
            "--sitzung".into(),
            self.sitzung()?.into(),
            "--route".into(),
            (&self.route).into(),
            "--protokoll".into(),
            self.protokoll.clone().into_os_string(),
        ];
        a.extend(self.zusatz.iter().cloned());
        Some(a)
    }
}

/// The request bytes of one call: the head and the body, `Connection: close`.
#[must_use]
pub fn anfrage_bytes(koerper: &[u8]) -> Vec<u8> {
    let kopf = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: modellweg\r\nContent-Type: application/json\r\n\
         Accept: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        koerper.len()
    );
    let mut aus = kopf.into_bytes();
    aus.extend_from_slice(koerper);
    aus
}

/// The position after the first `\r\n\r\n`, or `None`.
fn kopf_ende(roh: &[u8]) -> Option<usize> {
    roh.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
}

/// The value of a header field (the name compared without regard to case).
///
/// # Errors
///
/// [`Fehlercode::ModellFehler`] when the field stands twice: the framing of the body would be ambiguous.
fn kopffeld<'a>(kopf: &'a str, name: &str) -> Result<Option<&'a str>, Fehlercode> {
    let mut gefunden = None;
    for zeile in kopf.split("\r\n").skip(1) {
        let Some((n, w)) = zeile.split_once(':') else {
            continue;
        };
        if n.trim().eq_ignore_ascii_case(name) {
            if gefunden.is_some() {
                return Err(Fehlercode::ModellFehler);
            }
            gefunden = Some(w.trim());
        }
    }
    Ok(gefunden)
}

/// Decodes a body in the framing `chunked`; the closing chunk must be there, or the answer is cut off.
fn chunked_lesen(mut rest: &[u8]) -> Result<Vec<u8>, Fehlercode> {
    let mut aus = Vec::new();
    loop {
        let i = rest
            .windows(2)
            .position(|w| w == b"\r\n")
            .ok_or(Fehlercode::ModellFehler)?;
        let zeile = std::str::from_utf8(&rest[..i]).map_err(|_| Fehlercode::ModellFehler)?;
        let groesse = zeile.split(';').next().unwrap_or_default().trim();
        let n = usize::from_str_radix(groesse, 16).map_err(|_| Fehlercode::ModellFehler)?;
        rest = &rest[i + 2..];
        if n == 0 {
            // Without trailers the closing chunk ends with the empty line; the trailers of a target are not read.
            return if rest.starts_with(b"\r\n") || kopf_ende(rest).is_some() {
                Ok(aus)
            } else {
                Err(Fehlercode::ModellFehler)
            };
        }
        if n > rest.len().saturating_sub(2) || rest[n..n + 2] != *b"\r\n" {
            return Err(Fehlercode::ModellFehler);
        }
        aus.extend_from_slice(&rest[..n]);
        rest = &rest[n + 2..];
    }
}

/// Splits the answer of the model path into the status and the body.
///
/// # Errors
///
/// [`Fehlercode::ModellFehler`] for a status line or head that is not HTTP/1.1, a body cut off (framing `chunked` without
/// the closing chunk, or a `Content-Length` that does not match), or an unknown framing.
pub fn antwort_zerlegen(roh: &[u8]) -> Result<(u16, Vec<u8>), Fehlercode> {
    let ende = kopf_ende(roh).ok_or(Fehlercode::ModellFehler)?;
    let kopf = std::str::from_utf8(&roh[..ende]).map_err(|_| Fehlercode::ModellFehler)?;
    let status = kopf
        .lines()
        .next()
        .filter(|z| z.starts_with("HTTP/1.1 "))
        .and_then(|z| z.get(9..12))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or(Fehlercode::ModellFehler)?;
    let koerper = &roh[ende..];
    let rahmung = kopffeld(kopf, "transfer-encoding")?;
    let laenge = kopffeld(kopf, "content-length")?;
    let body = match (rahmung, laenge) {
        (Some(r), None) if r.eq_ignore_ascii_case("chunked") => chunked_lesen(koerper)?,
        (None, Some(l)) => {
            let n: usize = l.parse().map_err(|_| Fehlercode::ModellFehler)?;
            if koerper.len() != n {
                return Err(Fehlercode::ModellFehler);
            }
            koerper.to_vec()
        }
        (None, None) => koerper.to_vec(),
        _ => return Err(Fehlercode::ModellFehler),
    };
    Ok((status, body))
}

/// A model path as a process, reached through its socket. It holds the child when the service started it.
pub struct ProzessModellweg {
    route: String,
    modell: String,
    #[cfg_attr(
        not(unix),
        allow(
            dead_code,
            reason = "only the Unix call reaches the model path through this socket"
        )
    )]
    socket: PathBuf,
    kind: Mutex<Option<Child>>,
}

impl ProzessModellweg {
    /// Starts the model path of `start` and waits for its readiness line (at most ten seconds). `modell` is the model of the
    /// registry; the model path itself checks every request against its own `--modell`.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::ModellwegStumm`] when the arguments are no keys, the program does not start or does not report
    /// readiness in time; the child is ended then.
    pub fn starten(start: &Modellstart, modell: &str) -> Result<Self, Fehlercode> {
        Self::starten_mit_frist(start, modell, Duration::from_secs(BEREIT_S))
    }

    /// [`ProzessModellweg::starten`] with a time limit of its own.
    ///
    /// # Errors
    ///
    /// As [`ProzessModellweg::starten`].
    pub fn starten_mit_frist(
        start: &Modellstart,
        modell: &str,
        frist: Duration,
    ) -> Result<Self, Fehlercode> {
        let argumente = start.argumente().ok_or(Fehlercode::ModellwegStumm)?;
        let mut kind = Command::new(&start.programm)
            .args(argumente)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Fehlercode::ModellwegStumm)?;
        let Some(stdout) = kind.stdout.take() else {
            kind_beenden(&mut kind);
            return Err(Fehlercode::ModellwegStumm);
        };
        if !bereit(stdout, frist) {
            kind_beenden(&mut kind);
            return Err(Fehlercode::ModellwegStumm);
        }
        Ok(Self {
            route: start.route.clone(),
            modell: modell.to_owned(),
            socket: start.socket.clone(),
            kind: Mutex::new(Some(kind)),
        })
    }

    /// A model path that runs already and that the service does not own.
    #[must_use]
    pub fn verbunden(route: &str, modell: &str, socket: PathBuf) -> Self {
        Self {
            route: route.to_owned(),
            modell: modell.to_owned(),
            socket,
            kind: Mutex::new(None),
        }
    }

    /// Ends the process if the service started it.
    pub fn beenden(&self) {
        let kind = self.kind.lock().ok().and_then(|mut k| k.take());
        if let Some(mut kind) = kind {
            kind_beenden(&mut kind);
        }
    }

    /// Sends the request and reads the answer to its end.
    #[cfg(unix)]
    fn austauschen(&self, anfrage: &[u8]) -> Result<Vec<u8>, Fehlercode> {
        use std::os::unix::net::UnixStream;
        let stumm = |_| Fehlercode::ModellwegStumm;
        let s = UnixStream::connect(&self.socket).map_err(stumm)?;
        let mut strom = frist::Strom::mit_frist(s, Duration::from_secs(AUFRUF_S));
        strom.write_all(anfrage).map_err(stumm)?;
        strom.flush().map_err(stumm)?;
        let mut roh = Vec::new();
        (&mut strom)
            .take(ANTWORT_MAX + 1)
            .read_to_end(&mut roh)
            .map_err(stumm)?;
        if u64::try_from(roh.len()).is_ok_and(|n| n > ANTWORT_MAX) {
            return Err(Fehlercode::ModellFehler);
        }
        Ok(roh)
    }

    /// There is no socket of this kind outside of Unix; the model path stays silent (fail closed).
    #[cfg(not(unix))]
    #[allow(
        clippy::unused_self,
        reason = "same signature as the Unix call, which uses the socket"
    )]
    fn austauschen(&self, _anfrage: &[u8]) -> Result<Vec<u8>, Fehlercode> {
        Err(Fehlercode::ModellwegStumm)
    }
}

impl Modellweg for ProzessModellweg {
    fn route(&self) -> &str {
        &self.route
    }

    #[cfg(unix)]
    fn erreichbar(&self) -> bool {
        std::os::unix::net::UnixStream::connect(&self.socket).is_ok()
    }

    #[cfg(not(unix))]
    fn erreichbar(&self) -> bool {
        false
    }

    fn rufe(&self, anfrage: &Value) -> Result<Value, Fehlercode> {
        let mut a = anfrage.clone();
        let o = a.as_object_mut().ok_or(Fehlercode::ModellFehler)?;
        o.insert("model".to_owned(), Value::from(self.modell.as_str()));
        o.insert("stream".to_owned(), Value::Bool(false));
        let koerper = serde_json::to_vec(&a).map_err(|_| Fehlercode::ModellFehler)?;
        let roh = self.austauschen(&anfrage_bytes(&koerper))?;
        let (status, body) = antwort_zerlegen(&roh)?;
        match status {
            200 => serde_json::from_slice(&body).map_err(|_| Fehlercode::ModellFehler),
            503 => Err(Fehlercode::ModellwegStumm),
            _ => Err(Fehlercode::ModellFehler),
        }
    }
}

/// The stand-in for a model path that did not start: it never answers and is not reachable. A route never falls back to
/// another one.
#[derive(Debug)]
pub struct StummerModellweg {
    route: String,
}

impl StummerModellweg {
    /// The stand-in for the route `route`.
    #[must_use]
    pub fn neu(route: &str) -> Self {
        Self {
            route: route.to_owned(),
        }
    }
}

impl Modellweg for StummerModellweg {
    fn route(&self) -> &str {
        &self.route
    }

    fn rufe(&self, _anfrage: &Value) -> Result<Value, Fehlercode> {
        Err(Fehlercode::ModellwegStumm)
    }

    fn erreichbar(&self) -> bool {
        false
    }
}

impl Drop for ProzessModellweg {
    fn drop(&mut self) {
        self.beenden();
    }
}

#[cfg(all(test, unix))]
mod tests;
