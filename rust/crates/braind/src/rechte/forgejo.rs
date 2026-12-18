//! Part b: the client of Forgejo (contract `braind`, sections 3.1, 3.3 and 11). HTTP/1.1 on the loopback, every call with the
//! token of the person. The trait lets the tests of part b run against a fake; [`ForgejoHttp`] is the real client with
//! `std` alone and a time limit through `frist` on every socket call.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::Fehlercode;
use crate::typen::Geheim;

/// A repository of `GET /api/v1/user/repos` as far as the rights need it.
#[derive(Clone, Debug, PartialEq)]
pub struct Repo {
    /// `owner/name`.
    pub voller_name: String,
    /// The field `permissions` as sent, missing as `None` (finding 0r).
    pub permissions: Option<Value>,
}

/// The tokens after the sign-in.
#[derive(Clone, Debug)]
pub struct Tokens {
    /// The access token.
    pub zugriff: Geheim,
    /// The refresh token.
    pub auffrischen: Geheim,
    /// Seconds until the access token expires.
    pub gueltig_s: u64,
}

/// One file of a write: the path, the new bytes and the state the writer saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datei {
    /// The path in the repository.
    pub pfad: String,
    /// The new bytes.
    pub inhalt: Vec<u8>,
    /// `None`: the file must not exist yet. `Some(sha256)`: the file must exist and its bytes must have this sha256.
    pub vorher_sha256: Option<String>,
}

/// The calls of `braind` at Forgejo.
pub trait Forgejo: Send + Sync {
    /// Exchanges the code of the sign-in (`OAuth` 2.0 with PKCE `S256`).
    ///
    /// # Errors
    ///
    /// [`Fehlercode::ForgejoFehler`], [`Fehlercode::ForgejoStumm`].
    fn tausche(&self, code: &str, verifier: &str) -> Result<Tokens, Fehlercode>;

    /// Refreshes the tokens.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::AnmeldungAbgelaufen`], [`Fehlercode::ForgejoStumm`].
    fn auffrischen(&self, auffrischen: &Geheim) -> Result<Tokens, Fehlercode>;

    /// `GET /api/v1/user`: the sign-in name.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::AnmeldungAbgelaufen`], [`Fehlercode::ForgejoStumm`].
    fn anmeldename(&self, token: &Geheim) -> Result<String, Fehlercode>;

    /// `GET /api/v1/user/repos`, every page.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::AnmeldungAbgelaufen`], [`Fehlercode::ForgejoStumm`].
    fn repos(&self, token: &Geheim) -> Result<Vec<Repo>, Fehlercode>;

    /// `GET /api/v1/repos/{owner}/{repo}/raw/{pfad}`: the raw bytes, `None` for a missing file.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::AnmeldungAbgelaufen`], [`Fehlercode::ForgejoStumm`].
    fn datei(&self, token: &Geheim, raum: &str, pfad: &str) -> Result<Option<Vec<u8>>, Fehlercode>;

    /// `POST /api/v1/repos/{owner}/{repo}/contents` (change files): every file in one commit, as the person. A file with
    /// `vorher_sha256` is changed only if its bytes still have this sha256; a file without it is created only if it does not
    /// exist yet.
    ///
    /// # Errors
    ///
    /// [`Fehlercode::SchreibrechtFehlt`], [`Fehlercode::StandVeraltet`], [`Fehlercode::ZielVorhanden`],
    /// [`Fehlercode::ForgejoStumm`].
    fn schreibe(
        &self,
        token: &Geheim,
        raum: &str,
        dateien: &[Datei],
        nachricht: &str,
    ) -> Result<(), Fehlercode>;
}

/// The most bytes of an answer that is JSON.
const MAX_JSON: usize = 16 * 1024 * 1024;
/// The most bytes of an answer that is a file.
const MAX_DATEI: usize = 64 * 1024 * 1024;
/// The most pages of the list of repositories.
const MAX_SEITEN: usize = 200;
/// The most repositories of one person.
const MAX_REPOS: usize = 10_000;
/// The number of repositories asked for per page.
const SEITE: usize = 50;

/// The real client: HTTP/1.1 with `Connection: close` to Forgejo on the loopback (contract, section 11).
#[derive(Clone, Debug)]
pub struct ForgejoHttp {
    adresse: SocketAddr,
    host: String,
    client_id: String,
    client_geheimnis: Geheim,
    rueckruf: String,
    frist: Duration,
}

/// The answer of one call.
struct Rohantwort {
    status: u16,
    koerper: Vec<u8>,
}

impl ForgejoHttp {
    /// Builds the client. `basis` is `http://127.0.0.1:<port>` or `http://[::1]:<port>` (a slash at the end is allowed);
    /// every other base is refused with `None`. `rueckruf` is the address the browser returns to.
    #[must_use]
    pub fn neu(
        basis: &str,
        client_id: &str,
        client_geheimnis: Geheim,
        rueckruf: &str,
    ) -> Option<Self> {
        let rest = basis.strip_prefix("http://")?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        let (host, port) = rest.rsplit_once(':')?;
        let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
        let ip = match host {
            "127.0.0.1" => IpAddr::V4(Ipv4Addr::LOCALHOST),
            "[::1]" => IpAddr::V6(Ipv6Addr::LOCALHOST),
            _ => return None,
        };
        if client_id.is_empty() {
            return None;
        }
        Some(Self {
            adresse: SocketAddr::new(ip, port),
            host: rest.to_owned(),
            client_id: client_id.to_owned(),
            client_geheimnis,
            rueckruf: rueckruf.to_owned(),
            frist: Duration::from_secs(20),
        })
    }

    /// Sets the time limit of one call.
    #[must_use]
    pub fn mit_frist(mut self, frist: Duration) -> Self {
        self.frist = frist;
        self
    }

    /// One call: connect, send, read the whole answer up to `max` bytes of body.
    fn senden(
        &self,
        methode: &str,
        ziel: &str,
        token: Option<&Geheim>,
        typ: Option<&str>,
        koerper: &[u8],
        max: usize,
    ) -> Result<Rohantwort, Fehlercode> {
        let ende = Instant::now() + self.frist;
        let mut kopf = format!(
            "{methode} {ziel} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept: application/json\r\nUser-Agent: braind\r\nContent-Length: {}\r\n",
            self.host,
            koerper.len()
        );
        if let Some(t) = token {
            if !token_form(t.offen()) {
                return Err(Fehlercode::AnmeldungAbgelaufen);
            }
            kopf.push_str("Authorization: Bearer ");
            kopf.push_str(t.offen());
            kopf.push_str("\r\n");
        }
        if let Some(typ) = typ {
            kopf.push_str("Content-Type: ");
            kopf.push_str(typ);
            kopf.push_str("\r\n");
        }
        kopf.push_str("\r\n");
        let mut s =
            frist::verbinden(&[self.adresse], ende).map_err(|_| Fehlercode::ForgejoStumm)?;
        s.write_all(kopf.as_bytes())
            .and_then(|()| s.write_all(koerper))
            .and_then(|()| s.flush())
            .map_err(|_| Fehlercode::ForgejoStumm)?;
        let mut roh: Vec<u8> = Vec::new();
        let mut stueck = vec![0u8; 65_536];
        let grenze = max.saturating_add(65_536);
        loop {
            let n = s.read(&mut stueck).map_err(|_| Fehlercode::ForgejoStumm)?;
            if n == 0 {
                break;
            }
            roh.extend_from_slice(&stueck[..n]);
            if roh.len() > grenze {
                return Err(Fehlercode::ForgejoFehler);
            }
        }
        antwort_lesen(&roh, max)
    }

    /// A call with a JSON answer; `Ok` only for the statuses in `gut`.
    fn json(
        &self,
        methode: &str,
        ziel: &str,
        token: Option<&Geheim>,
        koerper: Option<&Value>,
        gut: &[u16],
    ) -> Result<(u16, Value), Fehlercode> {
        let bytes = koerper.map(|v| v.to_string().into_bytes());
        let typ = bytes.as_ref().map(|_| "application/json");
        let a = self.senden(
            methode,
            ziel,
            token,
            typ,
            bytes.as_deref().unwrap_or_default(),
            MAX_JSON,
        )?;
        if !gut.contains(&a.status) {
            return Err(status_fehler(a.status));
        }
        let v = serde_json::from_slice(&a.koerper).map_err(|_| Fehlercode::ForgejoFehler)?;
        Ok((a.status, v))
    }

    /// The call of the token endpoint with the form `felder`.
    fn token_aufruf(
        &self,
        felder: &[(&str, &str)],
        abgelaufen: bool,
    ) -> Result<Tokens, Fehlercode> {
        let mut form = String::new();
        for (name, wert) in felder {
            if !form.is_empty() {
                form.push('&');
            }
            form.push_str(name);
            form.push('=');
            form.push_str(&prozent(wert));
        }
        let a = self.senden(
            "POST",
            "/login/oauth/access_token",
            None,
            Some("application/x-www-form-urlencoded"),
            form.as_bytes(),
            MAX_JSON,
        )?;
        if a.status != 200 {
            return Err(if abgelaufen && matches!(a.status, 400 | 401) {
                Fehlercode::AnmeldungAbgelaufen
            } else {
                status_fehler(a.status)
            });
        }
        let v: Value = serde_json::from_slice(&a.koerper).map_err(|_| Fehlercode::ForgejoFehler)?;
        let zugriff = v
            .get("access_token")
            .and_then(Value::as_str)
            .filter(|t| token_form(t))
            .ok_or(Fehlercode::ForgejoFehler)?;
        let auffrischen = v
            .get("refresh_token")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let gueltig_s = v.get("expires_in").and_then(Value::as_u64).unwrap_or(0);
        Ok(Tokens {
            zugriff: Geheim::neu(zugriff.to_owned()),
            auffrischen: Geheim::neu(auffrischen.to_owned()),
            gueltig_s,
        })
    }
}

impl Forgejo for ForgejoHttp {
    fn tausche(&self, code: &str, verifier: &str) -> Result<Tokens, Fehlercode> {
        self.token_aufruf(
            &[
                ("grant_type", "authorization_code"),
                ("client_id", &self.client_id),
                ("client_secret", self.client_geheimnis.offen()),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", &self.rueckruf),
            ],
            false,
        )
    }

    fn auffrischen(&self, auffrischen: &Geheim) -> Result<Tokens, Fehlercode> {
        self.token_aufruf(
            &[
                ("grant_type", "refresh_token"),
                ("client_id", &self.client_id),
                ("client_secret", self.client_geheimnis.offen()),
                ("refresh_token", auffrischen.offen()),
            ],
            true,
        )
    }

    fn anmeldename(&self, token: &Geheim) -> Result<String, Fehlercode> {
        let (_, v) = self.json("GET", "/api/v1/user", Some(token), None, &[200])?;
        v.get("login")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(Fehlercode::ForgejoFehler)
    }

    fn repos(&self, token: &Geheim) -> Result<Vec<Repo>, Fehlercode> {
        let mut alle: Vec<Repo> = Vec::new();
        for seite in 1..=MAX_SEITEN {
            let ziel = format!("/api/v1/user/repos?page={seite}&limit={SEITE}");
            let (_, v) = self.json("GET", &ziel, Some(token), None, &[200])?;
            let liste = v.as_array().ok_or(Fehlercode::ForgejoFehler)?;
            if liste.is_empty() {
                return Ok(alle);
            }
            for r in liste {
                let Some(name) = r.get("full_name").and_then(Value::as_str) else {
                    continue;
                };
                alle.push(Repo {
                    voller_name: name.to_owned(),
                    permissions: r.get("permissions").cloned(),
                });
            }
            if alle.len() > MAX_REPOS {
                return Err(Fehlercode::ForgejoFehler);
            }
        }
        // More pages than the limit: the list is incomplete, so there is no list (fail closed).
        Err(Fehlercode::ForgejoFehler)
    }

    fn datei(&self, token: &Geheim, raum: &str, pfad: &str) -> Result<Option<Vec<u8>>, Fehlercode> {
        let ziel = format!(
            "/api/v1/repos/{}/raw/{}",
            repo_pfad(raum)?,
            pfad_kodieren(pfad)
        );
        let a = self.senden("GET", &ziel, Some(token), None, &[], MAX_DATEI)?;
        match a.status {
            200 => Ok(Some(a.koerper)),
            404 => Ok(None),
            // A refused read is no missing file: for a companion note "missing" means the default level, so a 403 there
            // must not lower the class of the file (fail closed). Outside it is the same 404 as a missing file.
            403 => Err(Fehlercode::NichtGefunden),
            s => Err(status_fehler(s)),
        }
    }

    fn schreibe(
        &self,
        token: &Geheim,
        raum: &str,
        dateien: &[Datei],
        nachricht: &str,
    ) -> Result<(), Fehlercode> {
        let repo = repo_pfad(raum)?;
        let mut eintraege: Vec<Value> = Vec::with_capacity(dateien.len());
        for d in dateien {
            let blob = self.blob_sha(token, &repo, d)?;
            let operation = if blob.is_some() { "update" } else { "create" };
            let mut e = serde_json::json!({
                "operation": operation,
                "path": d.pfad,
                "content": base64_kodieren(&d.inhalt),
            });
            if let (Some(b), Some(obj)) = (blob, e.as_object_mut()) {
                obj.insert("sha".to_owned(), Value::String(b));
            }
            eintraege.push(e);
        }
        let koerper = serde_json::json!({ "message": nachricht, "files": eintraege });
        let ziel = format!("/api/v1/repos/{repo}/contents");
        let a = self.senden(
            "POST",
            &ziel,
            Some(token),
            Some("application/json"),
            koerper.to_string().as_bytes(),
            MAX_JSON,
        )?;
        match a.status {
            200 | 201 => Ok(()),
            403 => Err(Fehlercode::SchreibrechtFehlt),
            404 => Err(Fehlercode::NichtGefunden),
            409 | 422 => Err(Fehlercode::StandVeraltet),
            s => Err(status_fehler(s)),
        }
    }
}

impl ForgejoHttp {
    /// The blob key Forgejo needs for a change of an existing file, or `None` for a file to create. Checks the expected state:
    /// a file that must be new but exists is [`Fehlercode::ZielVorhanden`], a file that must exist but is missing or has other
    /// bytes is [`Fehlercode::StandVeraltet`].
    fn blob_sha(
        &self,
        token: &Geheim,
        repo: &str,
        d: &Datei,
    ) -> Result<Option<String>, Fehlercode> {
        let ziel = format!("/api/v1/repos/{repo}/contents/{}", pfad_kodieren(&d.pfad));
        let a = self.senden("GET", &ziel, Some(token), None, &[], MAX_DATEI)?;
        match (a.status, &d.vorher_sha256) {
            (404, None) => return Ok(None),
            (404, Some(_)) => return Err(Fehlercode::StandVeraltet),
            (200, _) => {}
            (s, _) => return Err(status_fehler(s)),
        }
        let Some(erwartet) = &d.vorher_sha256 else {
            return Err(Fehlercode::ZielVorhanden);
        };
        let v: Value = serde_json::from_slice(&a.koerper).map_err(|_| Fehlercode::ForgejoFehler)?;
        let blob = v
            .get("sha")
            .and_then(Value::as_str)
            .ok_or(Fehlercode::ForgejoFehler)?;
        let inhalt = v
            .get("content")
            .and_then(Value::as_str)
            .and_then(base64_lesen)
            .ok_or(Fehlercode::ForgejoFehler)?;
        if formate::kette::sha256_hex(&inhalt) != *erwartet {
            return Err(Fehlercode::StandVeraltet);
        }
        Ok(Some(blob.to_owned()))
    }
}

/// The error for a status the call did not expect.
fn status_fehler(status: u16) -> Fehlercode {
    match status {
        401 => Fehlercode::AnmeldungAbgelaufen,
        500..=599 => Fehlercode::ForgejoStumm,
        _ => Fehlercode::ForgejoFehler,
    }
}

/// Whether a token has a form that fits into a header value: visible ASCII, no space, at most 4096 bytes.
fn token_form(t: &str) -> bool {
    !t.is_empty() && t.len() <= 4096 && t.bytes().all(|b| (0x21..=0x7e).contains(&b))
}

/// Whether a segment of a repository path is a name Forgejo allows.
pub(crate) fn name_gut(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `owner/name` as the path part of a repository, checked; anything else is [`Fehlercode::ForgejoFehler`].
fn repo_pfad(raum: &str) -> Result<String, Fehlercode> {
    match raum.split_once('/') {
        Some((o, n)) if name_gut(o) && name_gut(n) => Ok(format!("{o}/{n}")),
        _ => Err(Fehlercode::ForgejoFehler),
    }
}

/// Percent-encodes everything but the unreserved characters.
fn prozent(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            aus.push(char::from(b));
        } else {
            aus.push('%');
            aus.push(char::from(b"0123456789ABCDEF"[usize::from(b >> 4)]));
            aus.push(char::from(b"0123456789ABCDEF"[usize::from(b & 15)]));
        }
    }
    aus
}

/// A path with every segment percent-encoded and the slashes kept.
fn pfad_kodieren(pfad: &str) -> String {
    pfad.split('/').map(prozent).collect::<Vec<_>>().join("/")
}

/// Standard Base64 with padding.
#[must_use]
pub fn base64_kodieren(daten: &[u8]) -> String {
    const TAFEL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut aus = String::with_capacity(daten.len().div_ceil(3) * 4);
    for stueck in daten.chunks(3) {
        let b0 = u32::from(stueck[0]);
        let b1 = u32::from(stueck.get(1).copied().unwrap_or(0));
        let b2 = u32::from(stueck.get(2).copied().unwrap_or(0));
        let wort = (b0 << 16) | (b1 << 8) | b2;
        aus.push(char::from(TAFEL[((wort >> 18) & 63) as usize]));
        aus.push(char::from(TAFEL[((wort >> 12) & 63) as usize]));
        if stueck.len() > 1 {
            aus.push(char::from(TAFEL[((wort >> 6) & 63) as usize]));
        } else {
            aus.push('=');
        }
        if stueck.len() > 2 {
            aus.push(char::from(TAFEL[(wort & 63) as usize]));
        } else {
            aus.push('=');
        }
    }
    aus
}

/// Reads standard Base64 with padding; line breaks are skipped, anything else outside the alphabet gives `None`.
#[must_use]
pub fn base64_lesen(text: &str) -> Option<Vec<u8>> {
    let mut aus: Vec<u8> = Vec::with_capacity(text.len() / 4 * 3);
    let mut wort: u32 = 0;
    let mut bits = 0u32;
    let mut gefuellt = 0usize;
    let mut ende = false;
    for b in text.bytes() {
        if b == b'\n' || b == b'\r' {
            continue;
        }
        if b == b'=' {
            ende = true;
            gefuellt += 1;
            continue;
        }
        if ende {
            return None;
        }
        let ziffer = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        wort = (wort << 6) | u32::from(ziffer);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            aus.push(u8::try_from((wort >> bits) & 0xff).ok()?);
        }
    }
    if gefuellt > 2 {
        return None;
    }
    Some(aus)
}

/// Splits the raw answer into status and body; decodes `chunked`.
fn antwort_lesen(roh: &[u8], max: usize) -> Result<Rohantwort, Fehlercode> {
    let kopf_ende = roh
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(Fehlercode::ForgejoFehler)?;
    let kopf = std::str::from_utf8(&roh[..kopf_ende]).map_err(|_| Fehlercode::ForgejoFehler)?;
    let rest = &roh[kopf_ende + 4..];
    let mut zeilen = kopf.split("\r\n");
    let status = zeilen
        .next()
        .and_then(|z| {
            z.strip_prefix("HTTP/1.1 ")
                .or_else(|| z.strip_prefix("HTTP/1.0 "))
        })
        .and_then(|z| z.get(..3))
        .and_then(|z| z.parse::<u16>().ok())
        .ok_or(Fehlercode::ForgejoFehler)?;
    let mut laenge: Option<usize> = None;
    let mut chunked = false;
    for z in zeilen {
        let Some((name, wert)) = z.split_once(':') else {
            return Err(Fehlercode::ForgejoFehler);
        };
        let name = name.trim().to_ascii_lowercase();
        let wert = wert.trim();
        if name == "content-length" {
            let n: usize = wert.parse().map_err(|_| Fehlercode::ForgejoFehler)?;
            if laenge.is_some_and(|alt| alt != n) {
                return Err(Fehlercode::ForgejoFehler);
            }
            laenge = Some(n);
        } else if name == "transfer-encoding" && wert.to_ascii_lowercase().contains("chunked") {
            chunked = true;
        }
    }
    let koerper = if chunked {
        chunks_lesen(rest, max).ok_or(Fehlercode::ForgejoFehler)?
    } else if let Some(n) = laenge {
        if rest.len() < n || n > max {
            return Err(Fehlercode::ForgejoFehler);
        }
        rest[..n].to_vec()
    } else {
        if rest.len() > max {
            return Err(Fehlercode::ForgejoFehler);
        }
        rest.to_vec()
    };
    Ok(Rohantwort { status, koerper })
}

/// Decodes a body in `chunked` form; `None` for a form error or a body above `max`.
fn chunks_lesen(mut roh: &[u8], max: usize) -> Option<Vec<u8>> {
    let mut aus: Vec<u8> = Vec::new();
    loop {
        let ende = roh.windows(2).position(|w| w == b"\r\n")?;
        let zeile = std::str::from_utf8(&roh[..ende]).ok()?;
        let n = usize::from_str_radix(zeile.split(';').next()?.trim(), 16).ok()?;
        roh = &roh[ende + 2..];
        if n == 0 {
            return Some(aus);
        }
        // The size comes from the server: bound it before any sum or cut, so that a size near `usize::MAX` is a form
        // error and never an overflow.
        let mit_ende = n.checked_add(2)?;
        let gesamt = aus.len().checked_add(n)?;
        if n > max || gesamt > max || roh.len() < mit_ende || &roh[n..mit_ende] != b"\r\n" {
            return None;
        }
        aus.extend_from_slice(&roh[..n]);
        roh = &roh[mit_ende..];
    }
}
