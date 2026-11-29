//! One read-only `GET` at the local server of a route (contract `modellwahl`, section 3): HTTP/1.1 with
//! `Connection: close`, no cookie, no redirect, one time limit for the whole call, at most [`KOERPER_MAX`] bytes of
//! body, `Content-Length` or `chunked`. A key goes only into the one call the measurement asks for
//! (`Authorization: Bearer`, as the model path sets it) and only to the addresses of the one resolution of the target
//! ([`Ort`]). No thread: "Lauf starten" must stay single-threaded before its children. The resolution of a name has no
//! own limit (std has none); a target of the form `127.0.0.1` resolves without a lookup.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use einstellungen::json::Wert;

use crate::lokal::Abruf;
use crate::schluessel::{Geheim, loeschen};

/// The start of the head with the key, as the model path writes it (contract 8, section 10).
const KOPF_SCHLUESSEL: &[u8] = b"Authorization: Bearer ";
/// The end of every request.
const ENDE: &[u8] = b"Connection: close\r\n\r\n";

/// The target of the measurement: host and port, resolved once. Every call goes only to these addresses.
pub(crate) struct Ort<'a> {
    tls: bool,
    host: &'a str,
    port: u16,
    adressen: Vec<SocketAddr>,
}

impl<'a> Ort<'a> {
    /// Resolves `host` and `port` once; `None` if the name has no address.
    pub(crate) fn neu(tls: bool, host: &'a str, port: u16) -> Option<Ort<'a>> {
        let adressen: Vec<SocketAddr> = (host, port).to_socket_addrs().ok()?.collect();
        (!adressen.is_empty()).then_some(Ort {
            tls,
            host,
            port,
            adressen,
        })
    }

    /// A key may go to this target the way the model path sends it: with TLS, or with `http` only on the loopback
    /// `127.0.0.1` (contract 8, section 6; contract 2 allows `http` only there).
    pub(crate) fn schluessel_erlaubt(&self) -> bool {
        self.tls || self.host == "127.0.0.1"
    }
}

/// Most bytes of a body.
pub const KOERPER_MAX: usize = 1 << 20;
/// Most bytes of the head.
const KOPF_MAX: usize = 16 * 1024;
/// Most bytes of an answer that are read.
const ROH_MAX: usize = KOPF_MAX + KOERPER_MAX;

/// The time left until `ende`, `None` when it is up.
fn rest(ende: Instant) -> Option<Duration> {
    ende.checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
}

/// `GET <pfad>` at `ort` within `frist`, with `schluessel` in the head when it is given. The answer to a call with the
/// key passes the leak lock of the model path (contract 8, section 7): if its bytes or a text of its body hold the key,
/// it is [`Abruf::Gesperrt`]. The bytes of that answer are zeroed afterwards.
pub(crate) fn holen(
    ort: &Ort<'_>,
    pfad: &str,
    frist: Duration,
    schluessel: Option<&[u8]>,
) -> Abruf {
    let ende = Instant::now() + frist;
    let anfrage = anfrage(ort, pfad, schluessel);
    let Some((mut roh, ganz)) = roh_holen(ort, anfrage.bytes(), ende) else {
        return Abruf::NichtErreichbar;
    };
    drop(anfrage);
    let a = antwort(&roh, ganz);
    let Some(k) = schluessel else {
        return a;
    };
    let gesperrt = enthaelt(&roh, k)
        || matches!(&a, Abruf::Antwort { koerper: Some(w), .. } if wert_enthaelt(w, k));
    loeschen(&mut roh);
    if gesperrt { Abruf::Gesperrt } else { a }
}

/// The bytes of the request: the plain `GET`, and the head with the key only when `schluessel` is given. One buffer with
/// its final capacity, so the key is never copied while the request is built; it is zeroed on drop.
fn anfrage(ort: &Ort<'_>, pfad: &str, schluessel: Option<&[u8]>) -> Geheim {
    let kopf = format!(
        "GET {pfad} HTTP/1.1\r\nHost: {}:{}\r\nAccept: application/json\r\nUser-Agent: werkbank-modellwahl/1\r\n",
        ort.host, ort.port
    );
    let mit = schluessel.map_or(0, |k| KOPF_SCHLUESSEL.len() + k.len() + 2);
    let mut a = Geheim::mit_kapazitaet(kopf.len() + mit + ENDE.len());
    a.anhaengen(kopf.as_bytes());
    if let Some(k) = schluessel {
        a.anhaengen(KOPF_SCHLUESSEL);
        a.anhaengen(k);
        a.anhaengen(b"\r\n");
    }
    a.anhaengen(ENDE);
    a
}

/// Whether `heu` holds the bytes of `nadel` (a key has at least one byte).
fn enthaelt(heu: &[u8], nadel: &[u8]) -> bool {
    heu.windows(nadel.len()).any(|w| w == nadel)
}

/// Whether a text of `w`, a key of an object included, holds the bytes of `k` (a JSON escape does not hide the key).
fn wert_enthaelt(w: &Wert, k: &[u8]) -> bool {
    match w {
        Wert::Text(t) => enthaelt(t.as_bytes(), k),
        Wert::Liste(l) => l.iter().any(|x| wert_enthaelt(x, k)),
        Wert::Objekt(f) => f
            .iter()
            .any(|(n, x)| enthaelt(n.as_bytes(), k) || wert_enthaelt(x, k)),
        Wert::Null | Wert::Bool(_) | Wert::Ganzzahl(_) | Wert::Kommazahl(_) => false,
    }
}

/// The bytes of the answer and whether the server closed the connection (all bytes are there). The limits of the time
/// are set on the TCP socket itself ([`Strom`]), so they hold for the TLS stream on top of it as well.
fn roh_holen(ort: &Ort<'_>, anfrage: &[u8], ende: Instant) -> Option<(Vec<u8>, bool)> {
    let mut strom = None;
    for a in &ort.adressen {
        if let Ok(s) = TcpStream::connect_timeout(a, rest(ende)?) {
            strom = Some(s);
            break;
        }
    }
    let strom = Strom { s: strom?, ende };
    if ort.tls {
        let tls = native_tls::TlsConnector::new()
            .ok()?
            .connect(ort.host, strom)
            .ok()?;
        lesen(tls, anfrage, ende)
    } else {
        lesen(strom, anfrage, ende)
    }
}

/// A socket whose reads and writes take a time limit.
trait Sockel: Read + Write {
    /// Sets the limit of the reads (`lesen`) or of the writes to `d`.
    fn frist_setzen(&self, lesen: bool, d: Duration) -> std::io::Result<()>;
}

impl Sockel for TcpStream {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> std::io::Result<()> {
        if lesen {
            self.set_read_timeout(Some(d))
        } else {
            self.set_write_timeout(Some(d))
        }
    }
}

/// The TCP socket of one call. Each read and each write has the time left until `ende` as its limit, and one that a
/// signal interrupted (`EINTR`) is tried again while time is left; when the time is up it is `TimedOut`. A socket with
/// a time limit gives `EINTR` on a signal even under `SA_RESTART` (signal(7)); under Linux a child that another thread
/// of the process starts and waits for is enough (measured). The socket lies below TLS, so the handshake and the TLS
/// stream never see `EINTR` either.
#[derive(Debug)]
struct Strom<S> {
    s: S,
    ende: Instant,
}

impl<S: Sockel> Strom<S> {
    /// `f` on the socket with the time left as the limit of the reads (`lesen`) or of the writes, again after `EINTR`.
    fn versuchen<T>(
        &mut self,
        lesen: bool,
        mut f: impl FnMut(&mut S) -> std::io::Result<T>,
    ) -> std::io::Result<T> {
        loop {
            let r = rest(self.ende).ok_or(std::io::ErrorKind::TimedOut)?;
            self.s.frist_setzen(lesen, r)?;
            match f(&mut self.s) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                x => return x,
            }
        }
    }
}

impl<S: Sockel> Read for Strom<S> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.versuchen(true, |s| s.read(b))
    }
}

impl<S: Sockel> Write for Strom<S> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.versuchen(false, |s| s.write(b))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.versuchen(false, Write::flush)
    }
}

/// Sends `anfrage` on `s` and reads until the end of the connection, the time is up (`ende`), a fault or more than the
/// limit came. The socket below `s` sets the limit of each read and write ([`Strom`]).
fn lesen(mut s: impl Read + Write, anfrage: &[u8], ende: Instant) -> Option<(Vec<u8>, bool)> {
    s.write_all(anfrage).ok()?;
    s.flush().ok()?;
    Some(sammeln(&mut s, || rest(ende).is_some()))
}

/// Reads `s` until its end (`true`), a fault, more than [`ROH_MAX`] bytes or `zeit` says the time is up (`false`);
/// `zeit` runs before each read and sets the limit of the next one.
fn sammeln(s: &mut impl Read, mut zeit: impl FnMut() -> bool) -> (Vec<u8>, bool) {
    let mut roh = Vec::new();
    let mut puffer = [0_u8; 8192];
    loop {
        if !zeit() {
            return (roh, false);
        }
        match s.read(&mut puffer) {
            Ok(0) => return (roh, true),
            Ok(n) => {
                roh.extend_from_slice(&puffer[..n]);
                if roh.len() > ROH_MAX {
                    return (roh, false);
                }
            }
            Err(_) => return (roh, false),
        }
    }
}

/// The answer of the bytes: the status of the status line and the body as strict JSON when it is complete. Without a
/// status line the server is taken as not reachable.
pub(crate) fn antwort(roh: &[u8], ganz: bool) -> Abruf {
    let Some(status) = status(roh) else {
        return Abruf::NichtErreichbar;
    };
    let koerper = koerper(roh, ganz).and_then(|k| einstellungen::json::lesen(&k).ok());
    Abruf::Antwort { status, koerper }
}

/// `HTTP/1.0` or `HTTP/1.1`, a space and three digits, then a space or the end of the line.
fn status(roh: &[u8]) -> Option<u16> {
    let rest = roh
        .strip_prefix(b"HTTP/1.1 ")
        .or_else(|| roh.strip_prefix(b"HTTP/1.0 "))?;
    let ziffern = rest.get(..3)?;
    if !ziffern.iter().all(u8::is_ascii_digit) || !matches!(rest.get(3), Some(b' ' | b'\r')) {
        return None;
    }
    std::str::from_utf8(ziffern).ok()?.parse().ok()
}

/// The body after the head: `chunked`, else exactly `Content-Length` bytes, else all bytes after a closed connection.
fn koerper(roh: &[u8], ganz: bool) -> Option<Vec<u8>> {
    let kopf_ende = roh.windows(4).position(|w| w == b"\r\n\r\n")?;
    if kopf_ende > KOPF_MAX {
        return None;
    }
    let kopf = std::str::from_utf8(&roh[..kopf_ende]).ok()?;
    let rest = &roh[kopf_ende + 4..];
    let mut laenge = None;
    let mut stueckweise = false;
    for zeile in kopf.split("\r\n").skip(1) {
        let (name, wert) = zeile.split_once(':')?;
        let wert = wert.trim();
        if name.eq_ignore_ascii_case("content-length") {
            if laenge.is_some() {
                return None;
            }
            laenge = Some(wert.parse::<usize>().ok()?);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            stueckweise = wert.eq_ignore_ascii_case("chunked");
            if !stueckweise {
                return None;
            }
        }
    }
    let k = if stueckweise {
        entstuecken(rest)?
    } else if let Some(n) = laenge {
        rest.get(..n)?.to_vec()
    } else if ganz {
        rest.to_vec()
    } else {
        return None;
    };
    (k.len() <= KOERPER_MAX).then_some(k)
}

/// The data of a `chunked` body up to the chunk of size 0; `None` for a broken or incomplete one.
fn entstuecken(mut rest: &[u8]) -> Option<Vec<u8>> {
    let mut aus = Vec::new();
    loop {
        let zeile_ende = rest.windows(2).position(|w| w == b"\r\n")?;
        let zeile = std::str::from_utf8(&rest[..zeile_ende]).ok()?;
        let groesse = zeile.split(';').next()?.trim();
        let n = usize::from_str_radix(groesse, 16).ok()?;
        rest = &rest[zeile_ende + 2..];
        if n == 0 {
            return Some(aus);
        }
        if n > KOERPER_MAX || aus.len() + n > KOERPER_MAX {
            return None;
        }
        aus.extend_from_slice(rest.get(..n)?);
        rest = rest.get(n..)?.strip_prefix(b"\r\n")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use einstellungen::json::Wert;

    fn objekt(a: &Abruf) -> bool {
        matches!(
            a,
            Abruf::Antwort {
                status: 200,
                koerper: Some(Wert::Objekt(_))
            }
        )
    }

    #[test]
    fn a_body_with_its_length_or_in_chunks_or_until_the_end() {
        let laenge = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"data\":[]}";
        assert!(objekt(&antwort(laenge, false)));
        let stuecke = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4;x=y\r\n{\"da\r\n7\r\nta\":[]}\r\n0\r\n\r\n";
        assert!(objekt(&antwort(stuecke, false)));
        let bis_ende = b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"data\":[]}";
        assert!(objekt(&antwort(bis_ende, true)));
        // without the end of the connection a body without a length is incomplete
        assert_eq!(
            antwort(bis_ende, false),
            Abruf::Antwort {
                status: 200,
                koerper: None
            }
        );
    }

    #[test]
    fn a_broken_answer_never_gives_a_body() {
        for roh in [
            &b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\n\r\n{\"data\":[]}"[..],
            b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nContent-Length: 11\r\n\r\n{\"data\":[]}",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n{\"data\":[]}",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"da\r\n",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n{}\r\n0\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}xx0\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nKaputt\r\n\r\n{}",
            b"HTTP/1.1 200 OK\r\nContent-Length: 2",
            b"HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\n{\"a\":1,\"a\":2}",
        ] {
            assert_eq!(
                antwort(roh, true),
                Abruf::Antwort {
                    status: 200,
                    koerper: None
                },
                "{}",
                String::from_utf8_lossy(roh)
            );
        }
        let gross = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            KOERPER_MAX + 1,
            " ".repeat(KOERPER_MAX + 1)
        );
        assert_eq!(
            antwort(gross.as_bytes(), true),
            Abruf::Antwort {
                status: 200,
                koerper: None
            }
        );
        let kopf = format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\n{{}}", "a".repeat(KOPF_MAX));
        assert_eq!(
            antwort(kopf.as_bytes(), true),
            Abruf::Antwort {
                status: 200,
                koerper: None
            }
        );
        let stuecke = format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n0\r\n\r\n",
            KOERPER_MAX + 1,
            " ".repeat(KOERPER_MAX + 1)
        );
        assert_eq!(
            antwort(stuecke.as_bytes(), true),
            Abruf::Antwort {
                status: 200,
                koerper: None
            }
        );
    }

    #[test]
    fn only_a_status_line_of_http_1_counts() {
        assert_eq!(status(b"HTTP/1.1 404 Not Found\r\n"), Some(404));
        assert_eq!(status(b"HTTP/1.0 200\r\n"), Some(200));
        for roh in [
            &b"HTTP/2 200 OK\r\n"[..],
            b"HTTP/1.1 20 OK\r\n",
            b"HTTP/1.1 2000 OK\r\n",
            b"HTTP/1.1 2a0 OK\r\n",
            b"HTTP/1.1 +20 OK\r\n",
            b"HTTP/1.1 200x\r\n",
            b"HTTP/1.1 200",
            b"",
            b"SSH-2.0-x\r\n",
        ] {
            assert_eq!(status(roh), None, "{}", String::from_utf8_lossy(roh));
            assert_eq!(antwort(roh, true), Abruf::NichtErreichbar);
        }
    }

    #[test]
    fn a_closed_port_is_not_reachable_within_the_limit() {
        // a port that was free a moment ago: bound, read and closed again
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .expect("port");
        let t = Instant::now();
        assert_eq!(
            holen(
                &Ort::neu(false, "127.0.0.1", port).expect("loopback"),
                "/v1/models",
                Duration::from_secs(2),
                None
            ),
            Abruf::NichtErreichbar
        );
        assert!(t.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn a_silent_server_ends_at_the_limit() {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = hoerer.local_addr().expect("addr").port();
        let t = Instant::now();
        // the server accepts (backlog) and never answers; a watcher of 5 s makes a reader without a limit red, not hang
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ort = Ort::neu(false, "127.0.0.1", port).expect("loopback");
            let _ = tx.send(holen(&ort, "/v1/models", Duration::from_millis(300), None));
        });
        let a = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the reader ends within its limit");
        assert_eq!(a, Abruf::NichtErreichbar);
        let dauer = t.elapsed();
        assert!(
            dauer >= Duration::from_millis(290) && dauer < Duration::from_secs(2),
            "{dauer:?}"
        );
        drop(hoerer);
    }

    /// A connected pair on the loopback: the side of the reader and the side of the server.
    fn paar() -> (TcpStream, TcpStream) {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = hoerer.local_addr().expect("addr").port();
        let s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        let (drin, _) = hoerer.accept().expect("accept");
        (s, drin)
    }

    #[test]
    fn the_request_is_a_plain_get_without_a_key() {
        let (s, mut drin) = paar();
        let ende = Instant::now() + Duration::from_secs(2);
        let antwort_von_drin = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        drin.write_all(antwort_von_drin).expect("write");
        drin.shutdown(std::net::Shutdown::Write).expect("shutdown");
        let (roh, ganz) =
            lesen(Strom { s, ende }, b"GET /v1/models HTTP/1.1\r\n\r\n", ende).expect("read");
        assert!(ganz);
        assert_eq!(roh, antwort_von_drin);
        let mut gesehen = [0_u8; 64];
        let n = drin.read(&mut gesehen).expect("read");
        assert_eq!(&gesehen[..n], b"GET /v1/models HTTP/1.1\r\n\r\n");
    }

    /// A socket that gives `EINTR` `je` times before each read, write and flush, with the limits that were set; a read
    /// after them gives `fehler` when it is set.
    struct Gestoert {
        je: usize,
        noch: usize,
        fehler: Option<std::io::ErrorKind>,
        daten: Vec<u8>,
        geschrieben: Vec<u8>,
        geleert: usize,
        lesefristen: std::cell::Cell<usize>,
        schreibfristen: std::cell::Cell<usize>,
        groesste: std::cell::Cell<Duration>,
    }

    impl Gestoert {
        fn neu(je: usize, daten: &[u8]) -> Gestoert {
            Gestoert {
                je,
                noch: je,
                fehler: None,
                daten: daten.to_vec(),
                geschrieben: Vec::new(),
                geleert: 0,
                lesefristen: std::cell::Cell::new(0),
                schreibfristen: std::cell::Cell::new(0),
                groesste: std::cell::Cell::new(Duration::ZERO),
            }
        }

        /// `Err(EINTR)` while interruptions are left for this call, else the next call gets its `je` again.
        fn stoeren(&mut self) -> std::io::Result<()> {
            if self.noch > 0 {
                self.noch -= 1;
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            self.noch = self.je;
            Ok(())
        }
    }

    impl Read for Gestoert {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.stoeren()?;
            if let Some(k) = self.fehler {
                return Err(k.into());
            }
            let n = self.daten.len().min(b.len());
            b[..n].copy_from_slice(&self.daten[..n]);
            self.daten.drain(..n);
            Ok(n)
        }
    }

    impl Write for Gestoert {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.stoeren()?;
            self.geschrieben.extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.stoeren()?;
            self.geleert += 1;
            Ok(())
        }
    }

    impl Sockel for Gestoert {
        fn frist_setzen(&self, lesen: bool, d: Duration) -> std::io::Result<()> {
            let zahl = if lesen {
                &self.lesefristen
            } else {
                &self.schreibfristen
            };
            zahl.set(zahl.get() + 1);
            self.groesste.set(self.groesste.get().max(d));
            Ok(())
        }
    }

    #[test]
    fn a_signal_never_ends_a_read_or_a_write_while_time_is_left() {
        let antwort_von_drin = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        let ende = Instant::now() + Duration::from_secs(2);
        let mut s = Strom {
            s: Gestoert::neu(3, antwort_von_drin),
            ende,
        };
        let (roh, ganz) = lesen(&mut s, b"GET /v1/models HTTP/1.1\r\n\r\n", ende).expect("read");
        assert!(ganz);
        assert_eq!(roh, antwort_von_drin);
        assert!(objekt(&antwort(&roh, ganz)));
        let g = &s.s;
        assert_eq!(g.geschrieben, b"GET /v1/models HTTP/1.1\r\n\r\n");
        assert_eq!(g.geleert, 1);
        // each try sets the limit again: a write and a flush, a read of the data and a read of the end, 4 tries each
        assert_eq!((g.schreibfristen.get(), g.lesefristen.get()), (8, 8));
        assert!(g.groesste.get() <= Duration::from_secs(2));
        assert!(g.groesste.get() > Duration::ZERO);
    }

    #[test]
    fn a_signal_after_the_limit_ends_the_call_with_timed_out() {
        let t = Instant::now();
        let mut s = Strom {
            s: Gestoert::neu(usize::MAX, b"HTTP/1.1 200 OK\r\n\r\n"),
            ende: t + Duration::from_millis(50),
        };
        let fehler = s.read(&mut [0_u8; 8]).expect_err("no time left");
        assert_eq!(fehler.kind(), std::io::ErrorKind::TimedOut);
        let fehler = s.write(b"GET").expect_err("no time left");
        assert_eq!(fehler.kind(), std::io::ErrorKind::TimedOut);
        let dauer = t.elapsed();
        assert!(
            dauer >= Duration::from_millis(50) && dauer < Duration::from_secs(2),
            "{dauer:?}"
        );
        assert!(s.s.groesste.get() <= Duration::from_millis(50));
        // another fault comes back at once, after the interruptions before it
        let t = Instant::now();
        let mut kaputt = Gestoert::neu(2, b"");
        kaputt.fehler = Some(std::io::ErrorKind::ConnectionReset);
        let mut k = Strom {
            s: kaputt,
            ende: t + Duration::from_secs(2),
        };
        let fehler = k.read(&mut [0_u8; 8]).expect_err("reset");
        assert_eq!(fehler.kind(), std::io::ErrorKind::ConnectionReset);
        assert_eq!(k.s.lesefristen.get(), 3);
        assert!(t.elapsed() < Duration::from_secs(1));
        // a socket whose time is up is never asked again
        let vorher = s.s.lesefristen.get();
        assert!(s.read(&mut [0_u8; 8]).is_err());
        assert_eq!(s.s.lesefristen.get(), vorher);
    }

    fn ort(tls: bool, host: &'static str) -> Ort<'static> {
        Ort {
            tls,
            host,
            port: 11434,
            adressen: Vec::new(),
        }
    }

    #[test]
    fn the_request_carries_the_key_only_when_it_is_given() {
        let o = ort(false, "127.0.0.1");
        let ohne = anfrage(&o, "/v1/models", None);
        assert_eq!(
            ohne.bytes(),
            b"GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nAccept: application/json\r\nUser-Agent: werkbank-modellwahl/1\r\nConnection: close\r\n\r\n"
        );
        let mit = anfrage(&o, "/v1/models", Some(b"MARKE7q2x9w4"));
        assert_eq!(
            mit.bytes(),
            &b"GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nAccept: application/json\r\nUser-Agent: werkbank-modellwahl/1\r\nAuthorization: Bearer MARKE7q2x9w4\r\nConnection: close\r\n\r\n"[..]
        );
        // built in one buffer of its final size: no copy of the key is left behind by a growing buffer
        assert_eq!(mit.kapazitaet(), mit.bytes().len());
        assert_eq!(ohne.kapazitaet(), ohne.bytes().len());
    }

    #[test]
    fn a_key_goes_only_with_tls_or_to_the_loopback_address() {
        assert!(ort(false, "127.0.0.1").schluessel_erlaubt());
        assert!(ort(true, "127.0.0.1").schluessel_erlaubt());
        assert!(ort(true, "modelle.beispiel").schluessel_erlaubt());
        assert!(!ort(false, "localhost").schluessel_erlaubt());
        assert!(!ort(false, "10.0.0.5").schluessel_erlaubt());
        // a name without an address gives no target
        assert!(Ort::neu(false, "name.invalid", 1).is_none());
        assert!(Ort::neu(false, "127.0.0.1", 1).is_some_and(|o| o.adressen.len() == 1));
    }

    #[test]
    fn the_leak_lock_finds_the_key_in_every_text() {
        let k = b"MARKE";
        assert!(enthaelt(b"xMARKEy", k));
        assert!(enthaelt(b"MARKE", k));
        assert!(!enthaelt(b"MARK", k));
        assert!(!enthaelt(b"MARKxE", k));
        let w = |t: &str| einstellungen::json::lesen(t.as_bytes()).expect("json");
        assert!(wert_enthaelt(&w(r#""aMARKE""#), k));
        assert!(wert_enthaelt(&w(r#"[1,["MARKE"]]"#), k));
        assert!(wert_enthaelt(&w(r#"{"a":{"b":"MARKE"}}"#), k));
        assert!(wert_enthaelt(&w(r#"{"MARKE":1}"#), k));
        assert!(wert_enthaelt(&w(r#"{"x":1,"MARKE":1}"#), k));
        for ohne in [
            r#"{"a":"MARK","b":[true,null,1,1.5]}"#,
            "[]",
            "{}",
            "null",
            "1",
        ] {
            assert!(!wert_enthaelt(&w(ohne), k), "{ohne}");
        }
    }

    /// A server on the loopback that answers one request with `antwort` and returns the request it saw.
    fn einmal(antwort: &'static [u8]) -> (u16, std::thread::JoinHandle<Vec<u8>>) {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = hoerer.local_addr().expect("addr").port();
        let t = std::thread::spawn(move || {
            let (mut s, _) = hoerer.accept().expect("accept");
            let mut kopf = Vec::new();
            let mut b = [0_u8; 1];
            while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                kopf.push(b[0]);
            }
            let _ = s.write_all(antwort);
            kopf
        });
        (port, t)
    }

    #[test]
    fn a_call_with_the_key_keeps_it_out_of_its_result() {
        // a refusal: the result is the status, and its debug text does not hold the key
        let (port, t) = einmal(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 2\r\n\r\n{}");
        let o = Ort::neu(false, "127.0.0.1", port).expect("loopback");
        let a = holen(
            &o,
            "/v1/models",
            Duration::from_secs(2),
            Some(b"MARKE7q2x9w4"),
        );
        assert_eq!(
            a,
            Abruf::Antwort {
                status: 401,
                koerper: Some(Wert::Objekt(Vec::new()))
            }
        );
        assert!(!format!("{a:?}").contains("MARKE7q2x9w4"));
        // the server is joined only after the checks of the result: a call that never connects fails, it does not hang
        let gesehen = t.join().expect("server");
        assert!(enthaelt(
            &gesehen,
            b"\r\nAuthorization: Bearer MARKE7q2x9w4\r\n"
        ));
        // an echo of the key in the body: stopped
        let (port, t) = einmal(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 24\r\n\r\n{\"wrong\":\"MARKE7q2x9w4\"}",
        );
        let o = Ort::neu(false, "127.0.0.1", port).expect("loopback");
        let a = holen(
            &o,
            "/v1/models",
            Duration::from_secs(2),
            Some(b"MARKE7q2x9w4"),
        );
        assert_eq!(a, Abruf::Gesperrt);
        let _ = t.join();
        // the same answer to a call without the key is an answer as any other
        let (port, t) = einmal(
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 24\r\n\r\n{\"wrong\":\"MARKE7q2x9w4\"}",
        );
        let o = Ort::neu(false, "127.0.0.1", port).expect("loopback");
        let a = holen(&o, "/v1/models", Duration::from_secs(2), None);
        assert!(matches!(
            a,
            Abruf::Antwort {
                status: 401,
                koerper: Some(_)
            }
        ));
        assert!(!enthaelt(&t.join().expect("server"), b"MARKE"));
    }

    /// A source of `n` bytes, then a fault (`zu` false: the server keeps the connection open) or the end (`zu`).
    struct Quelle {
        rest: usize,
        zu: bool,
        lesungen: usize,
    }

    impl Read for Quelle {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.lesungen += 1;
            if self.rest == 0 {
                return if self.zu {
                    Ok(0)
                } else {
                    Err(std::io::ErrorKind::TimedOut.into())
                };
            }
            let n = self.rest.min(b.len());
            b[..n].fill(b'x');
            self.rest -= n;
            Ok(n)
        }
    }

    fn quelle(rest: usize, zu: bool) -> Quelle {
        Quelle {
            rest,
            zu,
            lesungen: 0,
        }
    }

    #[test]
    fn the_reader_stops_right_after_the_limit_and_not_before() {
        // exactly the limit and the end: all of it, complete
        let (roh, ganz) = sammeln(&mut quelle(ROH_MAX, true), || true);
        assert_eq!((roh.len(), ganz), (ROH_MAX, true));
        // one byte more and the end: the reader stops at the byte after the limit, incomplete
        let mut q = quelle(ROH_MAX + 1, true);
        let (roh, ganz) = sammeln(&mut q, || true);
        assert_eq!((roh.len(), ganz, q.lesungen), (ROH_MAX + 1, false, 131));
        // a fault after the data: incomplete
        let (roh, ganz) = sammeln(&mut quelle(10, false), || true);
        assert_eq!((roh.len(), ganz), (10, false));
        // the time is up before the second read
        let mut mal = 0;
        let mut q = quelle(100_000, true);
        let (roh, ganz) = sammeln(&mut q, || {
            mal += 1;
            mal < 2
        });
        assert_eq!((roh.len(), ganz, q.lesungen), (8192, false, 1));
    }

    #[test]
    fn the_head_and_the_body_at_their_limits() {
        // a head of exactly KOPF_MAX bytes before the empty line counts; one byte more does not
        let kopf = |laenge: usize| {
            let anfang = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nX: ";
            format!("{anfang}{}\r\n\r\n{{}}", "a".repeat(laenge - anfang.len()))
        };
        assert_eq!(
            koerper(kopf(KOPF_MAX).as_bytes(), true),
            Some(b"{}".to_vec())
        );
        assert_eq!(koerper(kopf(KOPF_MAX + 1).as_bytes(), true), None);
        // a body of exactly KOERPER_MAX bytes counts, by length and up to the end; one byte more does not
        for n in [KOERPER_MAX, KOERPER_MAX + 1] {
            let k = " ".repeat(n);
            let mit_laenge = format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\n\r\n{k}");
            let bis_ende = format!("HTTP/1.1 200 OK\r\n\r\n{k}");
            let soll = (n == KOERPER_MAX).then(|| k.clone().into_bytes());
            assert_eq!(koerper(mit_laenge.as_bytes(), true), soll, "{n}");
            assert_eq!(koerper(bis_ende.as_bytes(), true), soll, "{n}");
        }
    }

    #[test]
    fn chunks_up_to_the_limit_and_their_sum() {
        let stuecke = |groessen: &[usize]| {
            let mut t = String::new();
            for g in groessen {
                let groesse = format!("{g:x}");
                t.push_str(&groesse);
                t.push_str("\r\n");
                t.push_str(&"a".repeat(*g));
                t.push_str("\r\n");
            }
            t.push_str("0\r\n\r\n");
            t.into_bytes()
        };
        assert_eq!(
            entstuecken(&stuecke(&[KOERPER_MAX])).map(|k| k.len()),
            Some(KOERPER_MAX)
        );
        assert_eq!(entstuecken(&stuecke(&[KOERPER_MAX + 1])), None);
        assert_eq!(
            entstuecken(&stuecke(&[KOERPER_MAX - 1, 1])).map(|k| k.len()),
            Some(KOERPER_MAX)
        );
        assert_eq!(entstuecken(&stuecke(&[KOERPER_MAX, 1])), None);
        assert_eq!(entstuecken(&stuecke(&[3, 4])), Some(b"aaaaaaa".to_vec()));
        assert_eq!(entstuecken(&stuecke(&[])), Some(Vec::new()));
    }
}
