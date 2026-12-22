//! One blocking `POST` with a JSON body at the vector index, HTTP/1.1 with `Connection: close`: no cookie, no redirect
//! (a `3xx` answer is an answer like any other, never a second call), one time limit for the whole call, and at most
//! `antwort_max` bytes of body, with `Content-Length` or `chunked`. TLS with the trust store of the system (`native-tls`,
//! as in the model path). A key goes only to an address that [`Adresse::schluessel_erlaubt`] names: `https`, or the
//! loopback address of the machine.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Most bytes of the head of an answer.
const KOPF_MAX: usize = 16 * 1024;

const FORM: &str = "Vektorindex-Antwort: ungültige Form";
const ZU_GROSS: &str = "Vektorindex-Antwort: zu groß";
const UNVOLLSTAENDIG: &str = "Vektorindex-Antwort: unvollständig";

/// The address of the vector index: `http://host[:port][/pfad]` or `https://...`, no user part, no query, no fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Adresse {
    pub(crate) tls: bool,
    /// The host name or the literal of the address, an IPv6 literal without brackets.
    pub(crate) host: String,
    pub(crate) port: u16,
    /// The base path without the closing `/`; empty for none.
    pub(crate) pfad: String,
}

impl Adresse {
    /// Reads the address; `None` for another scheme, a user part, a query, a fragment, a blank or control character, or a
    /// host out of form.
    pub(crate) fn lesen(url: &str) -> Option<Self> {
        let (tls, rest, standard) = match url.strip_prefix("https://") {
            Some(rest) => (true, rest, 443_u16),
            None => (false, url.strip_prefix("http://")?, 80_u16),
        };
        if !rest.is_ascii()
            || rest.contains(['@', '?', '#', '\\', ' '])
            || rest.bytes().any(|b| b.is_ascii_control())
        {
            return None;
        }
        let (hostteil, pfad) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let port_lesen = |text: &str| text.parse::<u16>().ok().filter(|p| *p > 0);
        let (host, port) = if let Some(innen) = hostteil.strip_prefix('[') {
            let (host, nach) = innen.split_once(']')?;
            host.parse::<Ipv6Addr>().ok()?;
            let port = match nach {
                "" => standard,
                nach => port_lesen(nach.strip_prefix(':')?)?,
            };
            (host.to_owned(), port)
        } else {
            let (host, port) = match hostteil.split_once(':') {
                Some((host, port)) => (host, port_lesen(port)?),
                None => (hostteil, standard),
            };
            let gut = !host.is_empty()
                && host.len() <= 253
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
            if !gut {
                return None;
            }
            (host.to_ascii_lowercase(), port)
        };
        Some(Self {
            tls,
            host,
            port,
            pfad: pfad.trim_end_matches('/').to_owned(),
        })
    }

    /// Whether the host is a loopback address of the machine (`127.0.0.1`, `::1`); a name is never one, however it
    /// resolves.
    pub(crate) fn schleife(&self) -> bool {
        self.host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    }

    /// A key may go to this address: over `https`, or over `http` to the loopback address only.
    pub(crate) fn schluessel_erlaubt(&self) -> bool {
        self.tls || self.schleife()
    }

    fn host_kopf(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == if self.tls { 443 } else { 80 } {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

/// An answer: its status and the bytes of its body.
#[derive(Debug)]
pub(crate) struct Antwort {
    pub(crate) status: u16,
    pub(crate) koerper: Vec<u8>,
}

fn anfrage(adresse: &Adresse, pfad: &str, schluessel: Option<&str>, koerper: &[u8]) -> Vec<u8> {
    let mut kopf = format!(
        "POST {pfad} HTTP/1.1\r\nHost: {}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        adresse.host_kopf(),
        koerper.len()
    );
    if let Some(schluessel) = schluessel {
        kopf.push_str("api-key: ");
        kopf.push_str(schluessel);
        kopf.push_str("\r\n");
    }
    kopf.push_str("Connection: close\r\n\r\n");
    let mut aus = kopf.into_bytes();
    aus.extend_from_slice(koerper);
    aus
}

/// Sends `koerper` as `POST pfad` and reads the answer within `frist`. `pfad` starts with `/` and is encoded by the
/// caller; `schluessel` goes into the head only when the caller has checked [`Adresse::schluessel_erlaubt`]. The error
/// texts name no address and no key.
pub(crate) fn post(
    adresse: &Adresse,
    pfad: &str,
    schluessel: Option<&str>,
    koerper: &[u8],
    frist: Duration,
    antwort_max: usize,
) -> Result<Antwort, &'static str> {
    let ende = Instant::now() + frist;
    let adressen: Vec<SocketAddr> = (adresse.host.as_str(), adresse.port)
        .to_socket_addrs()
        .map_err(|_| "Vektorindex nicht erreichbar")?
        .collect();
    let strom = frist::verbinden(&adressen, ende).map_err(|_| "Vektorindex nicht erreichbar")?;
    let anfrage = anfrage(adresse, pfad, schluessel, koerper);
    if adresse.tls {
        let tls = native_tls::TlsConnector::new()
            .map_err(|_| "TLS nicht verfügbar")?
            .connect(&adresse.host, strom)
            .map_err(|_| "TLS-Verbindung zum Vektorindex fehlgeschlagen")?;
        austausch(tls, &anfrage, antwort_max)
    } else {
        austausch(strom, &anfrage, antwort_max)
    }
}

fn austausch(
    mut strom: impl Read + Write,
    anfrage: &[u8],
    antwort_max: usize,
) -> Result<Antwort, &'static str> {
    strom
        .write_all(anfrage)
        .map_err(|_| "Vektorindex-Anfrage fehlgeschlagen")?;
    strom
        .flush()
        .map_err(|_| "Vektorindex-Anfrage fehlgeschlagen")?;
    let mut roh = Vec::new();
    let mut puffer = [0_u8; 16 * 1024];
    loop {
        if let Rahmen::Fertig(antwort) = rahmen(&roh, antwort_max, false)? {
            return Ok(antwort);
        }
        let n = strom
            .read(&mut puffer)
            .map_err(|_| "Vektorindex-Verbindung abgebrochen")?;
        if n == 0 {
            return match rahmen(&roh, antwort_max, true)? {
                Rahmen::Fertig(antwort) => Ok(antwort),
                Rahmen::Mehr => Err(UNVOLLSTAENDIG),
            };
        }
        roh.extend_from_slice(&puffer[..n]);
    }
}

enum Rahmen {
    /// More bytes are needed.
    Mehr,
    Fertig(Antwort),
}

/// Reads the head and decides whether `roh` holds the whole answer. `eof`: the connection is closed, so an answer without
/// a length ends here.
fn rahmen(roh: &[u8], antwort_max: usize, eof: bool) -> Result<Rahmen, &'static str> {
    let mut koepfe = [httparse::EMPTY_HEADER; 64];
    let mut kopf = httparse::Response::new(&mut koepfe);
    let kopf_laenge = match kopf.parse(roh) {
        Ok(httparse::Status::Complete(n)) => n,
        Ok(httparse::Status::Partial) => {
            return if roh.len() > KOPF_MAX {
                Err(ZU_GROSS)
            } else if eof {
                Err(UNVOLLSTAENDIG)
            } else {
                Ok(Rahmen::Mehr)
            };
        }
        Err(_) => return Err(FORM),
    };
    if kopf_laenge > KOPF_MAX {
        return Err(ZU_GROSS);
    }
    let status = kopf.code.ok_or(FORM)?;
    if status < 200 {
        return Err("Vektorindex-Antwort: unerwartete Zwischenantwort");
    }
    let mut laenge = None;
    let mut chunked = false;
    for h in kopf.headers.iter() {
        if h.name.eq_ignore_ascii_case("content-length") {
            let n = std::str::from_utf8(h.value)
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok())
                .ok_or(FORM)?;
            if laenge.replace(n).is_some() {
                return Err(FORM);
            }
        } else if h.name.eq_ignore_ascii_case("transfer-encoding") {
            let wert = std::str::from_utf8(h.value).map_err(|_| FORM)?;
            if !wert.trim().eq_ignore_ascii_case("chunked") {
                return Err("Vektorindex-Antwort: Transfer-Encoding nicht unterstützt");
            }
            chunked = true;
        }
    }
    if chunked && laenge.is_some() {
        return Err(FORM);
    }
    let rest = &roh[kopf_laenge..];
    if status == 204 || status == 304 {
        return Ok(Rahmen::Fertig(Antwort {
            status,
            koerper: Vec::new(),
        }));
    }
    if let Some(n) = laenge {
        if n > antwort_max {
            return Err(ZU_GROSS);
        }
        if rest.len() >= n {
            return Ok(Rahmen::Fertig(Antwort {
                status,
                koerper: rest[..n].to_vec(),
            }));
        }
        return if eof {
            Err(UNVOLLSTAENDIG)
        } else {
            Ok(Rahmen::Mehr)
        };
    }
    // Chunk lines and the closing line add a little to the body; twice the limit is room enough and bounds the memory.
    if rest.len() > antwort_max.saturating_mul(2) {
        return Err(ZU_GROSS);
    }
    if chunked {
        if !eof && !rest.ends_with(b"0\r\n\r\n") {
            return Ok(Rahmen::Mehr);
        }
        return match entstuecken(rest, antwort_max)? {
            Some(koerper) => Ok(Rahmen::Fertig(Antwort { status, koerper })),
            None if eof => Err(UNVOLLSTAENDIG),
            None => Ok(Rahmen::Mehr),
        };
    }
    if rest.len() > antwort_max {
        return Err(ZU_GROSS);
    }
    if eof {
        Ok(Rahmen::Fertig(Antwort {
            status,
            koerper: rest.to_vec(),
        }))
    } else {
        Ok(Rahmen::Mehr)
    }
}

/// The position of the first `\r\n` in `daten`.
fn zeilenende(daten: &[u8]) -> Option<usize> {
    daten.windows(2).position(|w| w == b"\r\n")
}

/// The body of a `chunked` message; `None` while the closing chunk and its empty line are not complete.
fn entstuecken(mut rest: &[u8], antwort_max: usize) -> Result<Option<Vec<u8>>, &'static str> {
    let mut aus = Vec::new();
    loop {
        let Some(ende) = zeilenende(rest) else {
            return Ok(None);
        };
        let zeile = std::str::from_utf8(&rest[..ende]).map_err(|_| FORM)?;
        let groesse = usize::from_str_radix(zeile.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| FORM)?;
        rest = &rest[ende + 2..];
        if groesse == 0 {
            // trailer lines up to the empty line
            loop {
                let Some(ende) = zeilenende(rest) else {
                    return Ok(None);
                };
                if ende == 0 {
                    return Ok(Some(aus));
                }
                rest = &rest[ende + 2..];
            }
        }
        if aus.len().saturating_add(groesse) > antwort_max {
            return Err(ZU_GROSS);
        }
        if rest.len() < groesse + 2 {
            return Ok(None);
        }
        if &rest[groesse..groesse + 2] != b"\r\n" {
            return Err(FORM);
        }
        aus.extend_from_slice(&rest[..groesse]);
        rest = &rest[groesse + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesen(url: &str) -> Option<Adresse> {
        Adresse::lesen(url)
    }

    #[test]
    fn adresse_form() {
        let a = lesen("https://Index.example.org:8443/basis/").unwrap();
        assert_eq!(
            a,
            Adresse {
                tls: true,
                host: "index.example.org".into(),
                port: 8443,
                pfad: "/basis".into()
            }
        );
        assert_eq!(lesen("http://127.0.0.1").unwrap().port, 80);
        assert_eq!(lesen("https://index.example.org").unwrap().port, 443);
        let v6 = lesen("http://[::1]:6333/x").unwrap();
        assert_eq!(
            (v6.host.as_str(), v6.port, v6.pfad.as_str()),
            ("::1", 6333, "/x")
        );
        assert_eq!(v6.host_kopf(), "[::1]:6333");
        for schlecht in [
            "ftp://a",
            "index.example.org",
            "https://",
            "https://u:p@index.example.org",
            "https://u@index.example.org",
            "https://index.example.org/?a=1",
            "https://index.example.org/#x",
            "https://index.example.org:0",
            "https://index.example.org:99999",
            "https://index example.org",
            "https://index.example.org/a\r\nb",
            "https://index.example.org\\x",
            "https://[::1",
            "https://[nicht-ip]:1",
            "https://ä.example.org",
            "HTTPS://index.example.org",
        ] {
            assert!(lesen(schlecht).is_none(), "{schlecht}");
        }
    }

    #[test]
    fn schluessel_nur_ueber_https_oder_schleife() {
        for (url, erlaubt) in [
            ("https://index.example.org", true),
            ("https://203.0.113.7", true),
            ("http://127.0.0.1:6333", true),
            ("http://[::1]:6333", true),
            ("http://127.0.0.2", true),
            ("http://index.example.org", false),
            ("http://203.0.113.7", false),
            ("http://localhost", false),
            ("http://[2001:db8::1]", false),
            ("http://127.0.0.1.example.org", false),
        ] {
            assert_eq!(lesen(url).unwrap().schluessel_erlaubt(), erlaubt, "{url}");
        }
    }

    fn antwort(roh: &[u8], eof: bool) -> Result<Option<Antwort>, &'static str> {
        rahmen(roh, 1000, eof).map(|r| match r {
            Rahmen::Mehr => None,
            Rahmen::Fertig(a) => Some(a),
        })
    }

    #[test]
    fn rahmen_mit_laenge() {
        let ganz = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nabcd";
        let a = antwort(ganz, false).unwrap().unwrap();
        assert_eq!((a.status, a.koerper.as_slice()), (200, b"abcd".as_slice()));
        assert!(antwort(&ganz[..ganz.len() - 1], false).unwrap().is_none());
        assert_eq!(
            antwort(&ganz[..ganz.len() - 1], true).unwrap_err(),
            UNVOLLSTAENDIG
        );
        assert!(antwort(&ganz[..10], false).unwrap().is_none());
        // more bytes than the length are cut off
        let a = antwort(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nabcd", false)
            .unwrap()
            .unwrap();
        assert_eq!(a.koerper, b"ab");
        assert!(antwort(b"HTTP/1.1 200 OK\r\nContent-Length: 2000\r\n\r\n", false).is_err());
        assert!(
            antwort(
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\nab",
                false
            )
            .is_err()
        );
        assert!(antwort(b"HTTP/1.1 200 OK\r\nContent-Length: zwei\r\n\r\nab", false).is_err());
    }

    #[test]
    fn rahmen_chunked() {
        let ganz = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=y\r\nde\r\n0\r\n\r\n";
        let a = antwort(ganz, false).unwrap().unwrap();
        assert_eq!(a.koerper, b"abcde");
        assert!(antwort(&ganz[..ganz.len() - 2], false).unwrap().is_none());
        assert_eq!(
            antwort(&ganz[..ganz.len() - 2], true).unwrap_err(),
            UNVOLLSTAENDIG
        );
        assert!(
            antwort(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\nab\r\n0\r\n\r\n",
                false
            )
            .is_err()
        );
        assert!(
            antwort(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nabc\r\n0\r\n\r\n",
                false
            )
            .is_err()
        );
        assert!(antwort(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n2\r\nab\r\n0\r\n\r\n", false).is_err());
        assert!(antwort(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n", false).is_err());
        // a body above the limit is refused as soon as a chunk says so
        assert!(
            antwort(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7d1\r\n",
                false
            )
            .unwrap()
            .is_none()
        );
        let gross = format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n7d1\r\n{}\r\n0\r\n\r\n",
            "a".repeat(2001)
        );
        assert_eq!(antwort(gross.as_bytes(), false).unwrap_err(), ZU_GROSS);
    }

    #[test]
    fn rahmen_ohne_laenge_und_sonderfaelle() {
        assert!(
            antwort(b"HTTP/1.1 200 OK\r\n\r\nabc", false)
                .unwrap()
                .is_none()
        );
        let a = antwort(b"HTTP/1.1 200 OK\r\n\r\nabc", true)
            .unwrap()
            .unwrap();
        assert_eq!(a.koerper, b"abc");
        let a = antwort(b"HTTP/1.1 204 No Content\r\n\r\n", false)
            .unwrap()
            .unwrap();
        assert_eq!((a.status, a.koerper.len()), (204, 0));
        let a = antwort(
            b"HTTP/1.1 302 Found\r\nLocation: http://x/\r\nContent-Length: 0\r\n\r\n",
            false,
        )
        .unwrap()
        .unwrap();
        assert_eq!(a.status, 302);
        assert!(antwort(b"HTTP/1.1 100 Continue\r\n\r\n", false).is_err());
        assert!(antwort(b"kein http\r\n\r\n", false).is_err());
        let zu_gross = format!("HTTP/1.1 200 OK\r\n\r\n{}", "a".repeat(1001));
        assert_eq!(antwort(zu_gross.as_bytes(), true).unwrap_err(), ZU_GROSS);
        let langer_kopf = format!("HTTP/1.1 200 OK\r\nX: {}", "a".repeat(KOPF_MAX + 1));
        assert!(antwort(langer_kopf.as_bytes(), false).is_err());
    }

    #[test]
    fn anfrage_traegt_schluessel_nur_wenn_gegeben() {
        let a = lesen("http://127.0.0.1:1/x").unwrap();
        let mit = String::from_utf8(anfrage(&a, "/x/p", Some("geheim"), b"{}")).unwrap();
        assert!(mit.starts_with("POST /x/p HTTP/1.1\r\nHost: 127.0.0.1:1\r\n"));
        assert!(mit.contains("\r\napi-key: geheim\r\n"));
        assert!(mit.ends_with("Connection: close\r\n\r\n{}"));
        let ohne = String::from_utf8(anfrage(&a, "/x/p", None, b"{}")).unwrap();
        assert!(!ohne.to_ascii_lowercase().contains("api-key"));
    }
}
