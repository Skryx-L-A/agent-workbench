//! The way to a model target or an MCP server: TCP, TLS with the truststore of the system (plain TCP only for a loopback
//! host), one HTTP/1.1 request, the head of the answer and its body (length, chunked, or up to the close).
//!
//! Deadlines (section 3, addendum B05): connection and TLS within 10 s, the head of the answer within 600 s after the
//! request is sent, then no deadline while bytes flow. A broken deadline is `halter.ziel_fehler`.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use frist::Strom;
use serde_json::{Map, Value};

use crate::antwort::ANTWORTKOPF_VERBOTEN;
use crate::code::Code;
use crate::form::{KOPF_MAX, KOPFWERT_MAX};
use crate::konfig::Adresse;

/// Deadline for connection and TLS.
pub const FRIST_VERBINDEN: Duration = Duration::from_secs(10);
/// Deadline for the head of the answer.
pub const FRIST_KOPF: Duration = Duration::from_secs(600);
/// Largest head of an answer in bytes.
pub const KOPF_BYTES_MAX: usize = 1 << 20;

/// The TCP socket of a connection to a target. Each read and each write has its own limit, as `set_read_timeout` and
/// `set_write_timeout` set it, and runs through [`frist::Strom`] with that limit: a call that a signal interrupted
/// (`EINTR`) is tried again while its limit lasts, and a limit that ran out is `WouldBlock` or `TimedOut` as before.
/// A socket with a time limit gives `EINTR` on a signal even under `SA_RESTART` (signal(7)); under Linux a child that
/// another thread starts is enough. TLS lies on top of this socket, so the handshake and the TLS stream never see it.
#[derive(Debug)]
pub struct Tcp {
    s: TcpStream,
    lesen: Cell<Option<Duration>>,
    schreiben: Cell<Option<Duration>>,
}

impl Tcp {
    /// `s` with the limits it has now.
    #[must_use]
    pub fn neu(s: TcpStream) -> Tcp {
        let lesen = Cell::new(s.read_timeout().ok().flatten());
        let schreiben = Cell::new(s.write_timeout().ok().flatten());
        Tcp {
            s,
            lesen,
            schreiben,
        }
    }

    /// The socket itself, for polling, the blocking mode and the shutdown; a read or write on it has no limit of this
    /// socket and no protection against `EINTR`.
    #[must_use]
    pub fn tcp(&self) -> &TcpStream {
        &self.s
    }

    /// Sets the limit of each read, `None` for none.
    ///
    /// # Errors
    /// `InvalidInput` for a limit of zero, as `set_read_timeout`; the error of the socket for `None`.
    pub fn lesefrist(&self, frist: Option<Duration>) -> io::Result<()> {
        if frist.is_none() {
            self.s.set_read_timeout(None)?;
        }
        setzen(&self.lesen, frist)
    }

    /// Sets the limit of each write, `None` for none.
    ///
    /// # Errors
    /// `InvalidInput` for a limit of zero, as `set_write_timeout`; the error of the socket for `None`.
    pub fn schreibfrist(&self, frist: Option<Duration>) -> io::Result<()> {
        if frist.is_none() {
            self.s.set_write_timeout(None)?;
        }
        setzen(&self.schreiben, frist)
    }
}

fn setzen(zelle: &Cell<Option<Duration>>, frist: Option<Duration>) -> io::Result<()> {
    if frist.is_some_and(|d| d.is_zero()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a limit of zero",
        ));
    }
    zelle.set(frist);
    Ok(())
}

impl Read for Tcp {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self.lesen.get() {
            Some(d) => Strom::mit_frist(&self.s, d).read(b),
            None => (&self.s).read(b),
        }
    }
}

impl Write for Tcp {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self.schreiben.get() {
            Some(d) => Strom::mit_frist(&self.s, d).write(b),
            None => (&self.s).write(b),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        (&self.s).flush()
    }
}

/// A connection to a target: the bytes and the TCP socket below them (for limits and polling).
pub trait Leitung: Read + Write + Send {
    /// The TCP socket below with its limits.
    fn sockel(&self) -> &Tcp;

    /// The TCP socket itself (see [`Tcp::tcp`]).
    fn tcp(&self) -> &TcpStream {
        self.sockel().tcp()
    }
}

impl Leitung for Tcp {
    fn sockel(&self) -> &Tcp {
        self
    }
}

impl Leitung for native_tls::TlsStream<Tcp> {
    fn sockel(&self) -> &Tcp {
        self.get_ref()
    }
}

/// The code of a failed TLS handshake from the text of its error (contract, section 7, rows 28b and 28c): OpenSSL names a
/// chain without a known root `certificate verify failed` and a certificate for another host `hostname mismatch`. Every
/// other text, also those of the other systems, is `halter.ziel_fehler`. The check itself is never changed.
#[must_use]
pub fn tls_code(text: &str) -> Code {
    let t = text.to_ascii_lowercase();
    if t.contains("hostname mismatch") {
        Code::ZielTlsName
    } else if t.contains("certificate verify failed") {
        Code::ZielTlsKette
    } else {
        Code::ZielFehler
    }
}

/// Opens a connection to `a` within [`FRIST_VERBINDEN`].
///
/// # Errors
/// `halter.ziel_tls_kette` and `halter.ziel_tls_name` for a failed check of the certificate ([`tls_code`]),
/// `halter.ziel_fehler` for every other failure (name, connection, TLS, deadline).
pub fn verbinden(a: &Adresse) -> Result<Box<dyn Leitung>, Code> {
    let beginn = Instant::now();
    let adressen = (a.host.as_str(), a.port)
        .to_socket_addrs()
        .map_err(|_| Code::ZielFehler)?;
    let mut tcp = None;
    for adr in adressen {
        let rest = FRIST_VERBINDEN.saturating_sub(beginn.elapsed());
        if rest.is_zero() {
            break;
        }
        if let Ok(t) = TcpStream::connect_timeout(&adr, rest) {
            tcp = Some(t);
            break;
        }
    }
    let tcp = Tcp::neu(tcp.ok_or(Code::ZielFehler)?);
    let rest = FRIST_VERBINDEN
        .saturating_sub(beginn.elapsed())
        .max(Duration::from_millis(1));
    tcp.lesefrist(Some(rest)).map_err(|_| Code::ZielFehler)?;
    tcp.schreibfrist(Some(rest)).map_err(|_| Code::ZielFehler)?;
    let _ = tcp.tcp().set_nodelay(true);
    if !a.tls {
        return Ok(Box::new(tcp));
    }
    let verbinder = native_tls::TlsConnector::builder()
        .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
        .build()
        .map_err(|_| Code::ZielFehler)?;
    let strom = verbinder
        .connect(&a.host, tcp)
        .map_err(|e| tls_code(&e.to_string()))?;
    Ok(Box::new(strom))
}

/// The bytes of a request. `kopf` comes from the bridge (checked, no forbidden name); the holder adds `host`,
/// `accept-encoding: identity`, the key head and either `content-length` with `connection: close` or the upgrade.
#[must_use]
pub fn anfrage(
    methode: &str,
    ziel: &str,
    a: &Adresse,
    kopf: &Map<String, Value>,
    schluessel: &[u8],
    koerper: Option<&[u8]>,
    upgrade: bool,
) -> Vec<u8> {
    let mut b = Vec::with_capacity(512 + koerper.map_or(0, <[u8]>::len));
    b.extend_from_slice(format!("{methode} {ziel} HTTP/1.1\r\n").as_bytes());
    let host = if a.host.contains(':') {
        format!("[{}]", a.host)
    } else {
        a.host.clone()
    };
    let standard = if a.tls { 443 } else { 80 };
    if a.port == standard {
        b.extend_from_slice(format!("host: {host}\r\n").as_bytes());
    } else {
        b.extend_from_slice(format!("host: {host}:{}\r\n", a.port).as_bytes());
    }
    for (name, wert) in kopf {
        if let Some(w) = wert.as_str() {
            b.extend_from_slice(format!("{name}: {w}\r\n").as_bytes());
        }
    }
    b.extend_from_slice(b"accept-encoding: identity\r\n");
    b.extend_from_slice(a.kopf.as_bytes());
    b.extend_from_slice(b": ");
    b.extend_from_slice(a.vorsatz.as_bytes());
    b.extend_from_slice(schluessel);
    b.extend_from_slice(b"\r\n");
    if upgrade {
        b.extend_from_slice(b"upgrade: websocket\r\nconnection: upgrade\r\n");
    } else {
        let n = koerper.map_or(0, <[u8]>::len);
        if methode == "POST" || n > 0 {
            b.extend_from_slice(format!("content-length: {n}\r\n").as_bytes());
        }
        b.extend_from_slice(b"connection: close\r\n");
    }
    b.extend_from_slice(b"\r\n");
    if let Some(k) = koerper {
        b.extend_from_slice(k);
    }
    b
}

/// The head of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Antwortkopf {
    /// Status code.
    pub status: u16,
    /// Every head line, name in lower case, value without the space around it.
    pub zeilen: Vec<(String, String)>,
}

impl Antwortkopf {
    /// The first value of a head.
    #[must_use]
    pub fn wert(&self, name: &str) -> Option<&str> {
        self.zeilen
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, w)| w.as_str())
    }

    /// `true` if the head names this head at all.
    #[must_use]
    pub fn hat(&self, name: &str) -> bool {
        self.zeilen.iter().any(|(n, _)| n == name)
    }

    /// `halter.ziel_komprimiert` if `content-encoding` names anything but `identity` (section 4).
    #[must_use]
    pub fn komprimiert(&self) -> bool {
        self.zeilen
            .iter()
            .filter(|(n, _)| n == "content-encoding")
            .any(|(_, w)| {
                w.split(',')
                    .any(|t| !t.trim().eq_ignore_ascii_case("identity") && !t.trim().is_empty())
            })
    }

    /// The heads for `beginn`: all but the forbidden list, at most 64, each value at most 8192 printable characters;
    /// several lines of one name are joined with `, `.
    ///
    /// # Errors
    /// `halter.ziel_fehler` for too many or too long heads or a name or value outside the form.
    pub fn weiter(&self) -> Result<Map<String, Value>, Code> {
        let mut m: Map<String, Value> = Map::new();
        for (n, w) in &self.zeilen {
            if ANTWORTKOPF_VERBOTEN.contains(&n.as_str()) {
                continue;
            }
            let name_ok = (1..=64).contains(&n.len())
                && n.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
            if !name_ok || !w.bytes().all(|c| (0x20..=0x7e).contains(&c)) {
                return Err(Code::ZielFehler);
            }
            let neu = match m.get(n).and_then(Value::as_str) {
                Some(alt) => format!("{alt}, {w}"),
                None => w.clone(),
            };
            if neu.len() > KOPFWERT_MAX {
                return Err(Code::ZielFehler);
            }
            m.insert(n.clone(), Value::String(neu));
        }
        if m.len() > KOPF_MAX {
            return Err(Code::ZielFehler);
        }
        Ok(m)
    }
}

/// Reads the head of an answer within `frist`; returns the head and the bytes read after it.
///
/// # Errors
/// `halter.ziel_fehler` for a deadline, a close, a head over [`KOPF_BYTES_MAX`] or a head that is not HTTP/1.x.
pub fn kopf_lesen(l: &mut dyn Leitung, frist: Duration) -> Result<(Antwortkopf, Vec<u8>), Code> {
    let ende = Instant::now() + frist;
    let mut b = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        if let Some(pos) = b.windows(4).position(|f| f == b"\r\n\r\n") {
            let rest = b.split_off(pos + 4);
            return Ok((kopf_zerlegen(&b[..pos])?, rest));
        }
        if b.len() > KOPF_BYTES_MAX {
            return Err(Code::ZielFehler);
        }
        let rest = ende.saturating_duration_since(Instant::now());
        if rest.is_zero() {
            return Err(Code::ZielFehler);
        }
        l.sockel()
            .lesefrist(Some(rest))
            .map_err(|_| Code::ZielFehler)?;
        // the socket below tries a read again that a signal interrupted, so an error here is the end or a fault
        match l.read(&mut buf) {
            Ok(0) | Err(_) => return Err(Code::ZielFehler),
            Ok(n) => b.extend_from_slice(&buf[..n]),
        }
    }
}

fn kopf_zerlegen(b: &[u8]) -> Result<Antwortkopf, Code> {
    let text = std::str::from_utf8(b).map_err(|_| Code::ZielFehler)?;
    let mut zeilen = text.split("\r\n");
    let status_zeile = zeilen.next().ok_or(Code::ZielFehler)?;
    let mut teile = status_zeile.splitn(3, ' ');
    let fassung = teile.next().unwrap_or("");
    if fassung != "HTTP/1.1" && fassung != "HTTP/1.0" {
        return Err(Code::ZielFehler);
    }
    let status: u16 = teile
        .next()
        .filter(|s| s.len() == 3 && s.bytes().all(|c| c.is_ascii_digit()))
        .and_then(|s| s.parse().ok())
        .filter(|s| (100..=599).contains(s))
        .ok_or(Code::ZielFehler)?;
    let mut aus = Vec::new();
    for z in zeilen {
        let (n, w) = z.split_once(':').ok_or(Code::ZielFehler)?;
        if n.is_empty() || n.bytes().any(|c| c <= b' ' || c >= 0x7f) {
            return Err(Code::ZielFehler);
        }
        aus.push((
            n.to_ascii_lowercase(),
            w.trim_matches([' ', '\t']).to_owned(),
        ));
    }
    Ok(Antwortkopf {
        status,
        zeilen: aus,
    })
}

enum Art {
    Laenge(u64),
    Stueckweise(Stueck),
    BisEnde,
}

enum Stueck {
    Groesse(Vec<u8>),
    Daten(u64),
    DatenEnde(usize),
    Anhang(Vec<u8>),
    Fertig,
}

/// The body of an answer, decoded (length, chunked or up to the close).
pub struct Koerper<'a> {
    leitung: &'a mut dyn Leitung,
    vorrat: Vec<u8>,
    art: Art,
    fertig: bool,
}

impl<'a> Koerper<'a> {
    /// The body after `kopf`; `vorrat` are the bytes read after the head.
    ///
    /// # Errors
    /// `halter.ziel_fehler` for a `content-length` that is not a number or a transfer coding other than `chunked`.
    pub fn neu(
        leitung: &'a mut dyn Leitung,
        kopf: &Antwortkopf,
        vorrat: Vec<u8>,
        methode: &str,
    ) -> Result<Self, Code> {
        let ohne =
            methode == "HEAD" || kopf.status == 204 || kopf.status == 304 || kopf.status < 200;
        let art = if ohne {
            Art::Laenge(0)
        } else if let Some(te) = kopf.wert("transfer-encoding") {
            if !te.eq_ignore_ascii_case("chunked") {
                return Err(Code::ZielFehler);
            }
            Art::Stueckweise(Stueck::Groesse(Vec::new()))
        } else if let Some(cl) = kopf.wert("content-length") {
            Art::Laenge(cl.trim().parse().map_err(|_| Code::ZielFehler)?)
        } else {
            Art::BisEnde
        };
        // no deadline while bytes flow
        leitung
            .sockel()
            .lesefrist(None)
            .map_err(|_| Code::ZielFehler)?;
        Ok(Koerper {
            leitung,
            vorrat,
            art,
            fertig: false,
        })
    }

    fn roh(&mut self) -> Result<Option<Vec<u8>>, Code> {
        if !self.vorrat.is_empty() {
            return Ok(Some(std::mem::take(&mut self.vorrat)));
        }
        let mut buf = vec![0u8; 65_536];
        loop {
            match self.leitung.read(&mut buf) {
                Ok(0) => return Ok(None),
                Ok(n) => {
                    buf.truncate(n);
                    return Ok(Some(buf));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return Err(Code::ZielFehler),
            }
        }
    }

    /// The next decoded bytes, `None` at the end of the body.
    ///
    /// # Errors
    /// `halter.ziel_fehler` for a read error, a body cut before its length or a broken chunk.
    pub fn naechstes(&mut self) -> Result<Option<Vec<u8>>, Code> {
        loop {
            if self.fertig {
                return Ok(None);
            }
            match &mut self.art {
                Art::Laenge(0) => {
                    self.fertig = true;
                }
                Art::Laenge(rest) => {
                    let rest_n = *rest;
                    let Some(mut b) = self.roh()? else {
                        return Err(Code::ZielFehler);
                    };
                    // `truncate` keeps a shorter part as it is (a comparison before it could not be seen)
                    b.truncate(usize::try_from(rest_n).unwrap_or(usize::MAX));
                    if let Art::Laenge(r) = &mut self.art {
                        *r -= b.len() as u64;
                    }
                    return Ok(Some(b));
                }
                Art::BisEnde => match self.roh()? {
                    Some(b) => return Ok(Some(b)),
                    None => self.fertig = true,
                },
                Art::Stueckweise(_) => {
                    let Some(b) = self.roh()? else {
                        return Err(Code::ZielFehler);
                    };
                    let (aus, rest) = self.stuecke(&b)?;
                    self.vorrat = rest;
                    if !aus.is_empty() {
                        return Ok(Some(aus));
                    }
                }
            }
        }
    }

    /// Decodes chunked bytes; returns the data and what is left after the end.
    fn stuecke(&mut self, mut b: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Code> {
        let mut aus = Vec::new();
        let Art::Stueckweise(st) = &mut self.art else {
            return Err(Code::Intern);
        };
        while !b.is_empty() {
            match st {
                Stueck::Groesse(z) => {
                    let c = b[0];
                    b = &b[1..];
                    if c == b'\n' {
                        let zeile = std::str::from_utf8(z).map_err(|_| Code::ZielFehler)?;
                        let zeile = zeile.strip_suffix('\r').ok_or(Code::ZielFehler)?;
                        let hex = zeile.split(';').next().unwrap_or("").trim();
                        if hex.is_empty() || hex.len() > 15 {
                            return Err(Code::ZielFehler);
                        }
                        let n = u64::from_str_radix(hex, 16).map_err(|_| Code::ZielFehler)?;
                        *st = if n == 0 {
                            Stueck::Anhang(Vec::new())
                        } else {
                            Stueck::Daten(n)
                        };
                    } else {
                        if z.len() > 1024 {
                            return Err(Code::ZielFehler);
                        }
                        z.push(c);
                    }
                }
                Stueck::Daten(rest) => {
                    let n = usize::try_from(*rest).unwrap_or(usize::MAX).min(b.len());
                    aus.extend_from_slice(&b[..n]);
                    b = &b[n..];
                    *rest -= n as u64;
                    if *rest == 0 {
                        *st = Stueck::DatenEnde(0);
                    }
                }
                Stueck::DatenEnde(i) => {
                    let soll = if *i == 0 { b'\r' } else { b'\n' };
                    if b[0] != soll {
                        return Err(Code::ZielFehler);
                    }
                    b = &b[1..];
                    *st = if *i == 0 {
                        Stueck::DatenEnde(1)
                    } else {
                        Stueck::Groesse(Vec::new())
                    };
                }
                Stueck::Anhang(z) => {
                    z.push(b[0]);
                    b = &b[1..];
                    if z.len() > 65_536 {
                        return Err(Code::ZielFehler);
                    }
                    if z.ends_with(b"\r\n\r\n") || z.as_slice() == b"\r\n" {
                        *st = Stueck::Fertig;
                    }
                }
                Stueck::Fertig => break,
            }
        }
        if matches!(st, Stueck::Fertig) {
            self.fertig = true;
        }
        Ok((aus, b.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::net::TcpListener;

    /// Rows 28b and 28c (addendum "Gateway-Schlüssel im Halter", 18.12.2026): the texts of OpenSSL for a chain without a
    /// known root and for a certificate of another host give their own code. Counter-checks: every other failure of the
    /// handshake or of the connection stays `halter.ziel_fehler`.
    #[test]
    fn a_failed_check_of_the_certificate_has_its_own_code() {
        let kette = "error:0A000086:SSL routines:tls_post_process_server_certificate:certificate verify failed:../ssl/statem/statem_clnt.c:1889: (unable to get local issuer certificate)";
        let name = "error:0A000086:SSL routines:tls_post_process_server_certificate:certificate verify failed:../ssl/statem/statem_clnt.c:1889: (hostname mismatch)";
        assert_eq!(tls_code(kette), Code::ZielTlsKette);
        assert_eq!(tls_code(name), Code::ZielTlsName);
        assert_eq!(tls_code(&kette.to_ascii_uppercase()), Code::ZielTlsKette);
        for anders in [
            "error:0A00010B:SSL routines:ssl3_get_record:wrong version number",
            "connection reset by peer",
            "",
        ] {
            assert_eq!(tls_code(anders), Code::ZielFehler, "{anders}");
        }
        assert_eq!(
            Code::ZielTlsKette.paar(),
            ("halter.ziel_tls_kette", "TLS zum Ziel: Kette unbekannt")
        );
        assert_eq!(
            Code::ZielTlsName.paar(),
            ("halter.ziel_tls_name", "TLS zum Ziel: Hostname passt nicht")
        );
    }

    /// A target that answers the handshake with plain bytes is no failed check of the certificate: `halter.ziel_fehler`.
    #[test]
    fn a_target_without_tls_stays_ziel_fehler() {
        let horcher = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = horcher.local_addr().expect("addr").port();
        let faden = std::thread::spawn(move || {
            if let Ok((mut s, _)) = horcher.accept() {
                let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
            }
        });
        let a = Adresse {
            host: "localhost".to_owned(),
            port,
            tls: true,
            kopf: "authorization".to_owned(),
            vorsatz: "Bearer ".to_owned(),
        };
        assert_eq!(verbinden(&a).err(), Some(Code::ZielFehler));
        faden.join().expect("thread");
    }

    /// A way to a target with given reads (a real socket only for the deadlines): the parts in order, then the end.
    struct Schein {
        tcp: Tcp,
        _gegen: TcpStream,
        teile: VecDeque<io::Result<Vec<u8>>>,
    }

    impl Schein {
        fn neu(teile: Vec<io::Result<Vec<u8>>>) -> Self {
            let l = TcpListener::bind("127.0.0.1:0").expect("bind");
            let tcp = TcpStream::connect(l.local_addr().expect("addr")).expect("connect");
            let (gegen, _) = l.accept().expect("accept");
            Schein {
                tcp: Tcp::neu(tcp),
                _gegen: gegen,
                teile: teile.into(),
            }
        }
    }

    impl Read for Schein {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.teile.pop_front() {
                None => Ok(0),
                Some(Err(e)) => Err(e),
                Some(Ok(mut t)) => {
                    let n = t.len().min(buf.len());
                    buf[..n].copy_from_slice(&t[..n]);
                    if n < t.len() {
                        self.teile.push_front(Ok(t.split_off(n)));
                    }
                    Ok(n)
                }
            }
        }
    }

    impl Write for Schein {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Leitung for Schein {
        fn sockel(&self) -> &Tcp {
            &self.tcp
        }
    }

    fn koerper_von(teile: Vec<io::Result<Vec<u8>>>) -> Result<Vec<u8>, Code> {
        let mut l = Schein::neu(teile);
        let k = kopf_zerlegen(b"HTTP/1.1 200 OK").expect("head");
        let mut koerper = Koerper::neu(&mut l, &k, Vec::new(), "GET")?;
        let mut alles = Vec::new();
        let mut teile = 0;
        while let Some(b) = koerper.naechstes()? {
            teile += 1;
            assert!(teile < 1000, "the body gives parts without end");
            alles.extend_from_slice(&b);
        }
        Ok(alles)
    }

    /// The limits of the socket below TLS: a limit of zero is refused, as by std; a read and a write with a limit set
    /// it on the socket, and a limit that ran out is `WouldBlock` (Unix) or `TimedOut` (Windows); `None` clears it on the socket itself (a body has no
    /// deadline); a socket keeps the limits it had before.
    #[test]
    fn die_fristen_des_sockels() {
        let horcher = TcpListener::bind("127.0.0.1:0").expect("bind");
        let mut sockel =
            Tcp::neu(TcpStream::connect(horcher.local_addr().expect("addr")).expect("connect"));
        let (mut gegen, _) = horcher.accept().expect("accept");
        let art = |r: io::Result<()>| r.map_err(|e| e.kind());
        let null = Some(Duration::ZERO);
        assert_eq!(
            art(sockel.lesefrist(null)),
            Err(io::ErrorKind::InvalidInput)
        );
        assert_eq!(
            art(sockel.schreibfrist(null)),
            Err(io::ErrorKind::InvalidInput)
        );
        sockel
            .lesefrist(Some(Duration::from_millis(50)))
            .expect("limit");
        let mut puf = [0_u8; 4];
        // Unix reports a read limit that ran out as `WouldBlock`, Windows as `TimedOut` (WSAETIMEDOUT); both are the end
        // of the limit, as the reader of the target takes them (module head).
        let gelesen = sockel.read(&mut puf).map_err(|e| e.kind());
        assert!(
            matches!(
                gelesen,
                Err(io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
            ),
            "{gelesen:?}"
        );
        assert!(sockel.tcp().read_timeout().expect("limit").is_some());
        sockel.lesefrist(None).expect("none");
        assert_eq!(sockel.tcp().read_timeout().expect("limit"), None);
        sockel
            .schreibfrist(Some(Duration::from_secs(5)))
            .expect("limit");
        sockel.write_all(b"ab").expect("write");
        sockel.flush().expect("flush");
        assert!(sockel.tcp().write_timeout().expect("limit").is_some());
        sockel.schreibfrist(None).expect("none");
        assert_eq!(sockel.tcp().write_timeout().expect("limit"), None);
        let mut gelesen = [0_u8; 2];
        gegen.read_exact(&mut gelesen).expect("read");
        assert_eq!(&gelesen, b"ab");
        gegen.write_all(b"x").expect("write");
        assert_eq!(sockel.read(&mut puf).expect("read without a limit"), 1);
        let roh = TcpStream::connect(horcher.local_addr().expect("addr")).expect("connect");
        roh.set_read_timeout(Some(Duration::from_secs(3)))
            .expect("limit");
        roh.set_write_timeout(Some(Duration::from_secs(4)))
            .expect("limit");
        let sockel = Tcp::neu(roh);
        assert_eq!(
            (sockel.lesen.get(), sockel.schreiben.get()),
            (Some(Duration::from_secs(3)), Some(Duration::from_secs(4)))
        );
    }

    #[test]
    fn eine_unterbrechung_liest_weiter_ein_anderer_fehler_bricht_ab() {
        let unterbrochen = vec![
            Ok(b"ab".to_vec()),
            Err(io::Error::from(io::ErrorKind::Interrupted)),
            Ok(b"c".to_vec()),
        ];
        assert_eq!(koerper_von(unterbrochen), Ok(b"abc".to_vec()));
        let abgerissen = vec![
            Ok(b"ab".to_vec()),
            Err(io::Error::from(io::ErrorKind::ConnectionReset)),
            Ok(b"c".to_vec()),
        ];
        assert_eq!(koerper_von(abgerissen), Err(Code::ZielFehler));
    }

    /// A head of exactly `KOPF_BYTES_MAX` bytes before its empty line is read on; one byte more is too big.
    #[test]
    fn kopf_genau_an_der_grenze() {
        let mut vorn = b"HTTP/1.1 200 OK\r\nx: ".to_vec();
        vorn.resize(KOPF_BYTES_MAX, b'a');
        let mut l = Schein::neu(vec![Ok(vorn.clone()), Ok(b"\r\n\r\nrest".to_vec())]);
        let (k, rest) = kopf_lesen(&mut l, Duration::from_secs(10)).expect("exactly the limit");
        assert_eq!(k.status, 200);
        assert_eq!(rest, b"rest");
        vorn.push(b'a');
        let mut l = Schein::neu(vec![Ok(vorn), Ok(b"\r\n\r\n".to_vec())]);
        assert!(matches!(
            kopf_lesen(&mut l, Duration::from_secs(10)),
            Err(Code::ZielFehler)
        ));
    }

    /// The name of a passed head: 1 to 64 of `a-z`, `0-9`, `-`; each rule alone.
    #[test]
    fn namen_der_weitergegebenen_koepfe() {
        let weiter = |kopf: &str| {
            kopf_zerlegen(format!("HTTP/1.1 200 OK\r\n{kopf}").as_bytes())
                .expect("head")
                .weiter()
        };
        assert!(weiter(&format!("{}: 1", "a".repeat(64))).is_ok());
        assert_eq!(
            weiter(&format!("{}: 1", "a".repeat(65))),
            Err(Code::ZielFehler)
        );
        assert_eq!(weiter("x_y: 1"), Err(Code::ZielFehler));
        assert_eq!(weiter("x.y: 1"), Err(Code::ZielFehler));
        assert!(weiter("x-9: 1").is_ok());
    }

    /// The status: exactly three digits; `0200` is no status even though its number is.
    #[test]
    fn status_mit_genau_drei_ziffern() {
        assert!(kopf_zerlegen(b"HTTP/1.1 200 OK").is_ok());
        assert_eq!(
            kopf_zerlegen(b"HTTP/1.1 0200 OK").map(|k| k.status),
            Err(Code::ZielFehler)
        );
        assert_eq!(
            kopf_zerlegen(b"HTTP/1.1 +20 OK").map(|k| k.status),
            Err(Code::ZielFehler)
        );
    }

    #[test]
    fn kopf_und_weitergabe() {
        let k = kopf_zerlegen(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nSet-Cookie: a=b\r\nX-A: 1\r\nx-a: 2\r\nConnection: close",
        )
        .expect("head");
        assert_eq!(k.status, 200);
        let w = k.weiter().expect("heads");
        assert_eq!(
            w.get("content-type").and_then(Value::as_str),
            Some("text/event-stream")
        );
        assert_eq!(w.get("x-a").and_then(Value::as_str), Some("1, 2"));
        assert!(!w.contains_key("set-cookie") && !w.contains_key("connection"));
        assert!(!k.komprimiert());
        let k = kopf_zerlegen(b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip").expect("head");
        assert!(k.komprimiert());
        let k = kopf_zerlegen(b"HTTP/1.1 200 OK\r\nContent-Encoding: identity").expect("head");
        assert!(!k.komprimiert());
        assert!(kopf_zerlegen(b"HTTP/2 200").is_err());
        assert!(kopf_zerlegen(b"HTTP/1.1 999 x").is_err());
        let lang = format!("HTTP/1.1 200 OK\r\nx: {}", "a".repeat(8193));
        assert_eq!(
            kopf_zerlegen(lang.as_bytes()).expect("head").weiter(),
            Err(Code::ZielFehler)
        );
        let viele: String = (0..65).fold(String::new(), |mut s, i| {
            use std::fmt::Write;
            let _ = write!(s, "\r\nk{i}: v");
            s
        });
        let k = kopf_zerlegen(format!("HTTP/1.1 200 OK{viele}").as_bytes()).expect("head");
        assert_eq!(k.weiter(), Err(Code::ZielFehler));
    }
}
