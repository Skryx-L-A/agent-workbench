//! The way to the assignment point: one HTTPS request `POST` per request of contract vergabe, section 4.2, to the address of
//! the configuration, the body the bytes of the request, the answer the body of a `200`. TLS with the trust store of the system
//! (`native-tls`, as in modellwahl); the trust in a message rests on the signature of the assignment point, not on TLS.

use std::io::{Read, Write};
use std::net::ToSocketAddrs;
use std::time::{Duration, Instant};

use crate::ablauf::{Netzfehler, Transport};

/// The longest wait for one answer: the long poll of `abholen` holds up to 30 s (contract vergabe, section 4.2).
pub const FRIST: Duration = Duration::from_secs(45);

/// The largest answer the runner reads, head and body: a message of 65 536 bytes inside the answer, with room for the head.
pub const GROESSTE_ANTWORT: usize = 262_144;

/// The address of the assignment point, `https://host[:port]/pfad`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresse {
    /// The host name (no user, no IPv6 literal).
    pub host: String,
    /// The port, 443 without one.
    pub port: u16,
    /// The path, `/` without one.
    pub pfad: String,
}

impl Adresse {
    /// Reads the address; `None` for another scheme, a user part, a query, a fragment or a host out of form.
    #[must_use]
    pub fn lesen(text: &str) -> Option<Adresse> {
        let rest = text.strip_prefix("https://")?;
        if !rest.is_ascii() || rest.contains(['@', '?', '#', '[', ']', ' ', '\\']) {
            return None;
        }
        let (hostteil, pfad) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = match hostteil.split_once(':') {
            Some((h, p)) => (h, p.parse::<u16>().ok().filter(|p| *p > 0)?),
            None => (hostteil, 443),
        };
        let host_gut = !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
        let pfad_gut = pfad.bytes().all(|b| b.is_ascii_graphic());
        (host_gut && pfad_gut).then(|| Adresse {
            host: host.to_ascii_lowercase(),
            port,
            pfad: pfad.to_owned(),
        })
    }

    /// The bytes of the request: `POST` with the body, one connection per request.
    #[must_use]
    pub fn anfrage(&self, koerper: &[u8]) -> Vec<u8> {
        let host = if self.port == 443 {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        };
        let mut aus = format!(
            "POST {} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.pfad,
            koerper.len()
        )
        .into_bytes();
        aus.extend_from_slice(koerper);
        aus
    }
}

/// The body of an answer `200` with `Content-Length` (no chunks); `None` for every other answer.
#[must_use]
pub fn koerper(antwort: &[u8]) -> Option<Vec<u8>> {
    let mut koepfe = [httparse::EMPTY_HEADER; 32];
    let mut r = httparse::Response::new(&mut koepfe);
    let httparse::Status::Complete(laenge_kopf) = r.parse(antwort).ok()? else {
        return None;
    };
    if r.code != Some(200) {
        return None;
    }
    let mut laenge = None;
    for k in &*r.headers {
        if k.name.eq_ignore_ascii_case("transfer-encoding") {
            return None;
        }
        if k.name.eq_ignore_ascii_case("content-length") {
            let n = std::str::from_utf8(k.value)
                .ok()?
                .trim()
                .parse::<usize>()
                .ok()?;
            if laenge.is_some_and(|l| l != n) {
                return None;
            }
            laenge = Some(n);
        }
    }
    let n = laenge?;
    let rest = antwort.get(laenge_kopf..)?;
    (rest.len() == n).then(|| rest.to_vec())
}

/// HTTPS to the assignment point.
pub struct Https {
    adresse: Adresse,
    verbinder: native_tls::TlsConnector,
}

impl Https {
    /// The way to `adresse`, with TLS 1.2 at least: the default of `native-tls` depends on the backend of the system (review of
    /// 17.12.2026, N1). The name lookup before the connect has no deadline of its own (contract `runner`, section 15, OPEN).
    ///
    /// # Errors
    /// [`Netzfehler`] when TLS cannot be set up.
    pub fn neu(adresse: Adresse) -> Result<Https, Netzfehler> {
        let verbinder = native_tls::TlsConnector::builder()
            .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
            .build()
            .map_err(|_| Netzfehler)?;
        Ok(Https { adresse, verbinder })
    }
}

impl Transport for Https {
    fn senden(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Netzfehler> {
        let ende = Instant::now() + FRIST;
        let ziele: Vec<_> = (self.adresse.host.as_str(), self.adresse.port)
            .to_socket_addrs()
            .map_err(|_| Netzfehler)?
            .collect();
        let strom = frist::verbinden(&ziele, ende).map_err(|_| Netzfehler)?;
        let mut tls = self
            .verbinder
            .connect(&self.adresse.host, strom)
            .map_err(|_| Netzfehler)?;
        tls.write_all(&self.adresse.anfrage(anfrage))
            .map_err(|_| Netzfehler)?;
        tls.flush().map_err(|_| Netzfehler)?;
        let mut antwort = Vec::new();
        let mut stueck = [0u8; 16_384];
        loop {
            match tls.read(&mut stueck) {
                Ok(0) => break,
                Ok(n) => {
                    antwort.extend_from_slice(&stueck[..n]);
                    if antwort.len() > GROESSTE_ANTWORT {
                        return Err(Netzfehler);
                    }
                }
                Err(_) => return Err(Netzfehler),
            }
        }
        let _ = tls.shutdown();
        koerper(&antwort).ok_or(Netzfehler)
    }
}

#[cfg(test)]
mod tests {
    use super::{Adresse, koerper};

    #[test]
    fn the_address_takes_host_port_and_path() {
        assert_eq!(
            Adresse::lesen("https://Vergabe.example:8443/vergabe/v1"),
            Some(Adresse {
                host: "vergabe.example".into(),
                port: 8443,
                pfad: "/vergabe/v1".into()
            })
        );
        assert_eq!(
            Adresse::lesen("https://vergabe.example"),
            Some(Adresse {
                host: "vergabe.example".into(),
                port: 443,
                pfad: "/".into()
            })
        );
        for falsch in [
            "http://x/",
            "https://",
            "https://a@x/",
            "https://x:0/",
            "https://x:70000/",
            "https://x/?q",
            "https://[::1]/",
            "https://x/ a",
        ] {
            assert_eq!(Adresse::lesen(falsch), None, "{falsch}");
        }
    }

    #[test]
    fn the_request_carries_length_and_body() {
        let a = Adresse::lesen("https://x:8443/v").expect("Adresse");
        let r = String::from_utf8(a.anfrage(b"{}")).expect("utf8");
        assert!(r.starts_with("POST /v HTTP/1.1\r\nHost: x:8443\r\n"));
        assert!(r.ends_with("Content-Length: 2\r\nConnection: close\r\n\r\n{}"));
    }

    #[test]
    fn only_a_200_with_exact_length_is_an_answer() {
        assert_eq!(
            koerper(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"),
            Some(b"{}".to_vec())
        );
        assert_eq!(
            koerper(b"HTTP/1.1 500 X\r\nContent-Length: 2\r\n\r\n{}"),
            None
        );
        assert_eq!(
            koerper(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n{}"),
            None
        );
        assert_eq!(koerper(b"HTTP/1.1 200 OK\r\n\r\n{}"), None);
        assert_eq!(
            koerper(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n{}"
            ),
            None
        );
    }
}
