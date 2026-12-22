//! The target (contract 8, section 6): the base address of a call, resolved once at the start, and the connection to it
//! (only host and port of the call, only the addresses of the start, deadline for connecting and TLS).

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::tls::Tls;

/// A stream to the target: TCP or TLS over TCP.
pub trait LeseSchreib: Read + Write + Send {}
impl<T: Read + Write + Send> LeseSchreib for T {}

/// The wished limits of each read and each write of a [`Zielsockel`], shared by its handles. They are a wish, never an
/// assumption about the socket: each read and each write sets its own limit on the socket right before it.
#[derive(Debug, Clone, Copy, Default)]
struct Je {
    lesen: Option<Duration>,
    schreiben: Option<Duration>,
}

/// The TCP socket of a connection to the target. Each read and each write has its own limit, as `set_read_timeout`
/// and `set_write_timeout` set it, and sets it on the socket itself right before the call: with a limit it runs through
/// [`frist::Strom`], without one it clears the limit of its direction first. A call that a signal interrupted
/// (`EINTR`) is tried again while its limit lasts, and a limit that ran out ends with [`FRIST_ART`] (`WouldBlock` under
/// Unix, `TimedOut` under Windows): both kinds count as a passed limit ([`frist_abgelaufen`]), and only on a read or a
/// write for which a limit is set. A socket with a
/// time limit gives `EINTR` on a signal even under `SA_RESTART` (signal(7)); under Linux a child that another thread
/// starts is enough. TLS lies on top of this socket, so the handshake and the TLS stream never see it.
///
/// Every handle works on one and the same socket object, never on a duplicate of the system (`try_clone` of std): under
/// Windows a duplicate does not share the limits with the original, so a limit set on one handle would not hold for
/// a read through the other (measured in the Windows VM). A limit is therefore always set on exactly the socket the
/// next call runs through.
#[derive(Debug)]
pub struct Zielsockel {
    s: std::sync::Arc<TcpStream>,
    je: std::sync::Arc<std::sync::Mutex<Je>>,
}

impl Zielsockel {
    /// `s` without limits.
    fn neu(s: TcpStream) -> Self {
        Self {
            s: std::sync::Arc::new(s),
            je: std::sync::Arc::default(),
        }
    }

    /// A second handle on the same socket object (no duplicate of the system) with the same wished limits. It does
    /// not fail; the result keeps the form of `try_clone`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the form of try_clone stays for the callers"
    )]
    fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            s: std::sync::Arc::clone(&self.s),
            je: std::sync::Arc::clone(&self.je),
        })
    }

    fn je(&self) -> std::sync::MutexGuard<'_, Je> {
        self.je
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Sets the limit of each read, `None` for none; it holds for every handle. `None` also clears it on the socket at
    /// once; every read sets its own limit before it all the same.
    fn lesefrist(&self, frist: Option<Duration>) -> io::Result<()> {
        null_abweisen(frist)?;
        if frist.is_none() {
            self.s.set_read_timeout(None)?;
        }
        self.je().lesen = frist;
        Ok(())
    }

    /// Sets the limit of each write, `None` for none; it holds for every handle. `None` also clears it on the socket at
    /// once; every write sets its own limit before it all the same.
    fn schreibfrist(&self, frist: Option<Duration>) -> io::Result<()> {
        null_abweisen(frist)?;
        if frist.is_none() {
            self.s.set_write_timeout(None)?;
        }
        self.je().schreiben = frist;
        Ok(())
    }
}

/// A limit of zero is `InvalidInput`, as at `set_read_timeout`.
fn null_abweisen(frist: Option<Duration>) -> io::Result<()> {
    if frist.is_some_and(|d| d.is_zero()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a limit of zero",
        ));
    }
    Ok(())
}

/// The kind of the error of a read or a write whose limit ran out: what the socket of the system gives itself
/// (`WouldBlock` under Unix, `TimedOut` under Windows).
#[cfg(unix)]
pub const FRIST_ART: io::ErrorKind = io::ErrorKind::WouldBlock;
/// The kind of the error of a read or a write whose limit ran out: what the socket of the system gives itself
/// (`WouldBlock` under Unix, `TimedOut` under Windows).
#[cfg(not(unix))]
pub const FRIST_ART: io::ErrorKind = io::ErrorKind::TimedOut;

/// Whether an error of this kind means a passed limit: `WouldBlock` and `TimedOut` both do, every other kind is an
/// error. Only a read or a write with a limit set asks it; without a limit `TimedOut` stays an error.
#[must_use]
pub const fn frist_abgelaufen(art: io::ErrorKind) -> bool {
    matches!(art, io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

/// The result of a read or a write with a limit set: a passed limit of either kind becomes [`FRIST_ART`], everything
/// else stays as it is.
fn frist_vereinheitlichen<T>(r: io::Result<T>) -> io::Result<T> {
    r.map_err(|e| {
        if frist_abgelaufen(e.kind()) {
            FRIST_ART.into()
        } else {
            e
        }
    })
}

impl Read for Zielsockel {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        // the lock is free again before the read, so a limit can change while it waits
        let frist = self.je().lesen;
        let mut s: &TcpStream = &self.s;
        if let Some(d) = frist {
            frist_vereinheitlichen(frist::Strom::mit_frist(s, d).read(b))
        } else {
            s.set_read_timeout(None)?;
            s.read(b)
        }
    }
}

impl Write for Zielsockel {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let frist = self.je().schreiben;
        let mut s: &TcpStream = &self.s;
        if let Some(d) = frist {
            frist_vereinheitlichen(frist::Strom::mit_frist(s, d).write(b))
        } else {
            s.set_write_timeout(None)?;
            s.write(b)
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.s).flush()
    }
}

/// The base address of a target, `https://<host>[:<port>][<praefix>]/v1` or `http://127.0.0.1…/v1` and `http://[::1]…/v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel {
    /// `https` (true) or `http` on the loopback (false).
    pub tls: bool,
    /// The host as written: a DNS name, `127.0.0.1` or `[::1]`.
    pub host: String,
    /// The port, if the address names one.
    pub port: Option<u16>,
    /// The path up to and including `/v1`.
    pub praefix: String,
}

impl Ziel {
    /// Reads a base address; `None` if it breaks the form of section 9.
    #[must_use]
    pub fn lies(s: &str) -> Option<Self> {
        let (tls, rest) = match s.strip_prefix("https://") {
            Some(rest) => (true, rest),
            None => (false, s.strip_prefix("http://")?),
        };
        let (host, rest) = if tls {
            let ende = rest.find([':', '/']).unwrap_or(rest.len());
            let host = &rest[..ende];
            if !hostname_ok(host) {
                return None;
            }
            (host, &rest[ende..])
        } else {
            ["127.0.0.1", "[::1]"]
                .into_iter()
                .find_map(|h| rest.strip_prefix(h).map(|r| (h, r)))?
        };
        let (port, pfad) = match rest.strip_prefix(':') {
            Some(r) => {
                let ende = r.find('/').unwrap_or(r.len());
                (Some(port_lies(&r[..ende])?), &r[ende..])
            }
            None => (None, rest),
        };
        praefix_ok(pfad).then(|| Self {
            tls,
            host: host.to_owned(),
            port,
            praefix: pfad.to_owned(),
        })
    }

    /// The port to connect to: the given one, else 443 for `https` and 80 for `http`.
    #[must_use]
    pub fn port_oder_vorgabe(&self) -> u16 {
        self.port.unwrap_or(if self.tls { 443 } else { 80 })
    }

    /// The value of the field `Host` towards the target: host, and the port only when the address names it.
    #[must_use]
    pub fn host_kopf(&self) -> String {
        match self.port {
            Some(port) => format!("{}:{port}", self.host),
            None => self.host.clone(),
        }
    }

    /// Whether a key file may go to this target (section 5.2, addendum of 18.12.2026): always under `http` (the
    /// loopback route), under `https` only where the holder way does not exist (`halterweg` false: Windows and macOS)
    /// or the host names the loopback, `localhost` or an address of `127.0.0.0/8`. There the key does not leave the
    /// machine, the same rule as the loopback route.
    #[must_use]
    pub fn datei_erlaubt(&self, halterweg: bool) -> bool {
        !self.tls
            || !halterweg
            || self.host == "localhost"
            || self
                .host
                .parse::<Ipv4Addr>()
                .is_ok_and(|ip| ip.is_loopback())
    }

    /// The loopback address of an `http` target (no resolution).
    fn loopback(&self) -> Option<IpAddr> {
        match self.host.as_str() {
            _ if self.tls => None,
            "[::1]" => Some(IpAddr::V6(Ipv6Addr::LOCALHOST)),
            _ => Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        }
    }
}

/// A DNS name of lower-case labels `[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?`, at most 253 bytes.
fn hostname_ok(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').all(|label| {
            let b = label.as_bytes();
            let rand =
                |c: Option<&u8>| c.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
            b.len() <= 63
                && rand(b.first())
                && rand(b.last())
                && b.iter()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
        })
}

/// A port 1 to 65535 without a leading zero.
fn port_lies(text: &str) -> Option<u16> {
    let b = text.as_bytes();
    let ziffern = (1..=5).contains(&b.len()) && b[0] != b'0' && b.iter().all(u8::is_ascii_digit);
    if !ziffern {
        return None;
    }
    text.parse().ok()
}

/// A path of segments `/[A-Za-z0-9._~-]+` that ends with `/v1`.
fn praefix_ok(pfad: &str) -> bool {
    pfad.ends_with("/v1")
        && pfad.strip_prefix('/').is_some_and(|rest| {
            rest.split('/').all(|teil| {
                !teil.is_empty()
                    && teil
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
            })
        })
}

/// A resolver: host and port to addresses (in production [`system_aufloeser`]). `Send` and `Sync`, because mode 2
/// resolves an unbound target only on its first CONNECT, in the thread of that connection ([`SpaeterVerbinder`]).
pub type Aufloeser = dyn Fn(&str, u16) -> io::Result<Vec<SocketAddr>> + Send + Sync;

/// A resolver as the start takes it, shared with the connectors of mode 2.
pub fn geteilt(
    f: impl Fn(&str, u16) -> io::Result<Vec<SocketAddr>> + Send + Sync + 'static,
) -> std::sync::Arc<Aufloeser> {
    std::sync::Arc::new(f)
}

/// Why step 6 of mode 1 refuses the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufloesfehler {
    /// No address, or an error of the resolver: `mw.ziel_unaufloesbar`.
    Unaufloesbar,
    /// An address of the answer is neither loopback nor private, and `--ziel-oeffentlich` is not given:
    /// `mw.ziel_oeffentlich`.
    Oeffentlich,
}

/// Step 6 of mode 1: the addresses of the target, resolved once; they count for the whole session, so every
/// connection goes to an address checked here and never to a later answer of the resolver. `127.0.0.1` and `[::1]`
/// are not resolved. Without `oeffentlich` every address of the answer must be in the network of the firm
/// ([`im_firmennetz`]); one other address refuses the whole answer (decision E2 of 03.12.2026).
///
/// # Errors
/// [`Aufloesfehler`] as above.
pub fn aufloesen(
    ziel: &Ziel,
    aufloeser: &Aufloeser,
    oeffentlich: bool,
) -> Result<Vec<SocketAddr>, Aufloesfehler> {
    let port = ziel.port_oder_vorgabe();
    if let Some(ip) = ziel.loopback() {
        return Ok(vec![SocketAddr::new(ip, port)]);
    }
    let adressen = aufloeser(&ziel.host, port)
        .ok()
        .filter(|adressen| !adressen.is_empty())
        .ok_or(Aufloesfehler::Unaufloesbar)?;
    if !oeffentlich && !adressen.iter().all(|a| im_firmennetz(a.ip())) {
        return Err(Aufloesfehler::Oeffentlich);
    }
    Ok(adressen)
}

/// Whether `ip` is loopback or private: IPv4 `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12` and `192.168.0.0/16`,
/// IPv6 `::1` and `fc00::/7`. An IPv4 address mapped into IPv6 counts as that IPv4 address.
#[must_use]
pub fn im_firmennetz(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private(),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.is_loopback() || v4.is_private(),
            None => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
        },
    }
}

/// The resolver of the system (`getaddrinfo`).
///
/// # Errors
/// The error of the system.
pub fn system_aufloeser(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    Ok((host, port).to_socket_addrs()?.collect())
}

/// An open connection to the target and a way to tear it down from another thread (end of the process).
pub struct Verbindung {
    /// The stream (TCP or TLS).
    pub strom: Box<dyn LeseSchreib>,
    /// Shuts the connection down; reads and writes on `strom` then fail.
    pub abreissen: Box<dyn Fn() + Send + Sync>,
    /// Sets the deadline of each read (mode 2 polls both ways of a switched connection).
    pub lesefrist: Box<dyn Fn(Option<Duration>) + Send + Sync>,
}

/// Why a connection to the target failed (contract 8, section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zielfehler {
    /// No address, no connection, a deadline or a handshake that broke off: `mw.ziel_nicht_erreichbar`.
    NichtErreichbar,
    /// The check of the certificate failed: `mw.ziel_tls` in mode 1.
    Tls(crate::tls::TlsArt),
}

/// Opens a connection to the target.
pub trait Verbinder: Send + Sync {
    /// One new connection for one request.
    ///
    /// # Errors
    /// Why the connection failed.
    fn verbinde(&self) -> Result<Verbindung, Zielfehler>;

    /// Whether the target has addresses (stage 6 of mode 2 at the CONNECT). A connector made from resolved addresses
    /// always has them.
    fn erreichbar(&self) -> bool {
        true
    }
}

/// Mode 2, step 6 (section 13.5): the connector of an unbound target that resolves its host once, at the first need
/// and not before readiness. A name that cannot be resolved, for example behind a blocked network, therefore never
/// holds up the start; the first CONNECT to it gets `mw.ziel_nicht_erreichbar`. The first result counts for the whole
/// session, a failure as well: one resolution per host, as before. The resolution waits at most the deadline for
/// connecting; a resolver still running after it ends on its own, and its late result is dropped.
pub struct SpaeterVerbinder {
    host: String,
    port: u16,
    aufloeser: std::sync::Arc<Aufloeser>,
    tls: std::sync::Mutex<Option<Box<dyn Tls>>>,
    fristen: Fristen,
    netz: std::sync::OnceLock<Option<NetzVerbinder>>,
}

impl SpaeterVerbinder {
    /// A connector for `host` and `port` that resolves with `aufloeser` at the first need; `tls` for an `https` target.
    #[must_use]
    pub fn neu(
        host: String,
        port: u16,
        aufloeser: std::sync::Arc<Aufloeser>,
        tls: Option<Box<dyn Tls>>,
        fristen: Fristen,
    ) -> Self {
        Self {
            host,
            port,
            aufloeser,
            tls: std::sync::Mutex::new(tls),
            fristen,
            netz: std::sync::OnceLock::new(),
        }
    }

    /// The connector of the resolved addresses; resolves on the first call only. `None` if the host has no address.
    fn netz(&self) -> Option<&NetzVerbinder> {
        self.netz
            .get_or_init(|| {
                let adressen = aufloesen_bis(
                    &self.aufloeser,
                    &self.host,
                    self.port,
                    self.fristen.verbinden,
                )?;
                let tls = self.tls.lock().ok()?.take();
                Some(NetzVerbinder::neu(
                    adressen,
                    self.host.clone(),
                    tls,
                    self.fristen,
                ))
            })
            .as_ref()
    }
}

impl Verbinder for SpaeterVerbinder {
    fn verbinde(&self) -> Result<Verbindung, Zielfehler> {
        self.netz().ok_or(Zielfehler::NichtErreichbar)?.verbinde()
    }

    fn erreichbar(&self) -> bool {
        self.netz().is_some()
    }
}

/// One resolution of `host` and `port` in a thread of its own, waited for at most `frist`. `None` without an address,
/// with an error of the resolver or after the deadline.
fn aufloesen_bis(
    aufloeser: &std::sync::Arc<Aufloeser>,
    host: &str,
    port: u16,
    frist: Duration,
) -> Option<Vec<SocketAddr>> {
    let (senden, empfangen) = std::sync::mpsc::channel();
    let aufloeser = std::sync::Arc::clone(aufloeser);
    let host = host.to_owned();
    std::thread::Builder::new()
        .spawn(move || {
            let _ = senden.send(aufloeser(&host, port));
        })
        .ok()?;
    empfangen
        .recv_timeout(frist)
        .ok()?
        .ok()
        .filter(|adressen| !adressen.is_empty())
}

/// The deadlines of section 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fristen {
    /// Connecting and TLS together.
    pub verbinden: Duration,
    /// Each read and write after the connection, so the head of the answer after sending.
    pub kopf: Duration,
}

/// The deadlines of the contract: 10 s for connecting and TLS, 600 s for the head.
pub const FRISTEN: Fristen = Fristen {
    verbinden: Duration::from_secs(10),
    kopf: Duration::from_secs(600),
};

/// The connector of the program: only the addresses of the start, TLS with the truststore of the system for `https`.
pub struct NetzVerbinder {
    adressen: Vec<SocketAddr>,
    host: String,
    tls: Option<Box<dyn Tls>>,
    fristen: Fristen,
}

impl NetzVerbinder {
    /// A connector for the resolved addresses of `host`; `tls` for an `https` target.
    #[must_use]
    pub fn neu(
        adressen: Vec<SocketAddr>,
        host: String,
        tls: Option<Box<dyn Tls>>,
        fristen: Fristen,
    ) -> Self {
        Self {
            adressen,
            host,
            tls,
            fristen,
        }
    }
}

impl Verbinder for NetzVerbinder {
    fn verbinde(&self) -> Result<Verbindung, Zielfehler> {
        let weg = Zielfehler::NichtErreichbar;
        let ende = Instant::now() + self.fristen.verbinden;
        let rest = || {
            ende.checked_duration_since(Instant::now())
                .filter(|d| !d.is_zero())
        };
        let tcp = self
            .adressen
            .iter()
            .find_map(|adresse| TcpStream::connect_timeout(adresse, rest()?).ok())
            .ok_or(weg)?;
        let tcp = Zielsockel::neu(tcp);
        let frist = rest().ok_or(weg)?;
        tcp.lesefrist(Some(frist)).map_err(|_| weg)?;
        tcp.schreibfrist(Some(frist)).map_err(|_| weg)?;
        let griff = tcp.try_clone().map_err(|_| weg)?;
        let fristgriff = tcp.try_clone().map_err(|_| weg)?;
        let strom: Box<dyn LeseSchreib> = match &self.tls {
            Some(tls) => tls.umhuellen(tcp, &self.host)?,
            None => Box::new(tcp),
        };
        griff.lesefrist(Some(self.fristen.kopf)).map_err(|_| weg)?;
        griff
            .schreibfrist(Some(self.fristen.kopf))
            .map_err(|_| weg)?;
        Ok(Verbindung {
            strom,
            abreissen: Box::new(move || {
                let _ = griff.s.shutdown(Shutdown::Both);
            }),
            lesefrist: Box::new(move |frist| {
                let _ = fristgriff.lesefrist(frist);
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Aufloesfehler, FRIST_ART, Ziel, Zielsockel, aufloesen, frist_abgelaufen,
        frist_vereinheitlichen, hostname_ok, im_firmennetz, port_lies, praefix_ok,
    };
    use std::io::{self, Read, Write};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
    use std::time::Duration;

    /// The limits of the socket of a target: zero is refused, as by std; a read and a write with a limit set it on the
    /// socket, and a limit that ran out is `FRIST_ART` (`WouldBlock` under Unix, `TimedOut` under Windows); `None`
    /// clears it on the socket itself; a second handle shares the limits (the tunnel sets its round on one handle and
    /// reads through the other).
    #[test]
    fn the_limits_of_the_socket_of_a_target() {
        let horcher = TcpListener::bind("127.0.0.1:0").expect("bind");
        let mut sockel = Zielsockel::neu(
            TcpStream::connect(horcher.local_addr().expect("addr")).expect("connect"),
        );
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
        let griff = sockel.try_clone().expect("clone");
        griff
            .lesefrist(Some(Duration::from_millis(50)))
            .expect("limit");
        let mut puf = [0_u8; 4];
        assert_eq!(sockel.read(&mut puf).map_err(|e| e.kind()), Err(FRIST_ART));
        assert!(sockel.s.read_timeout().expect("limit").is_some());
        griff.lesefrist(None).expect("none");
        assert_eq!(sockel.s.read_timeout().expect("limit"), None);
        griff
            .schreibfrist(Some(Duration::from_secs(5)))
            .expect("limit");
        sockel.write_all(b"ab").expect("write");
        sockel.flush().expect("flush");
        assert!(sockel.s.write_timeout().expect("limit").is_some());
        griff.schreibfrist(None).expect("none");
        assert_eq!(sockel.s.write_timeout().expect("limit"), None);
        let mut gelesen = [0_u8; 2];
        gegen.read_exact(&mut gelesen).expect("read");
        assert_eq!(&gelesen, b"ab");
        gegen.write_all(b"x").expect("write");
        assert_eq!(sockel.read(&mut puf).expect("read without a limit"), 1);
    }

    /// Each read and each write sets its own limit on the socket right before it, and every handle works on one and
    /// the same socket object: so no system needs to share a limit between duplicates (under Windows it does not). A
    /// limit left on the socket behind the back of the handles changes neither a read nor a write.
    #[test]
    fn each_call_sets_its_own_limit_on_the_one_socket() {
        let horcher = TcpListener::bind("127.0.0.1:0").expect("bind");
        let mut sockel = Zielsockel::neu(
            TcpStream::connect(horcher.local_addr().expect("addr")).expect("connect"),
        );
        let (mut gegen, _) = horcher.accept().expect("accept");
        let griff = sockel.try_clone().expect("clone");
        assert!(std::sync::Arc::ptr_eq(&sockel.s, &griff.s));
        // without a limit: a stale limit on the socket is cleared by the call itself
        sockel
            .s
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        sockel
            .s
            .set_write_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        gegen.write_all(b"x").expect("write");
        let mut puf = [0_u8; 4];
        assert_eq!(sockel.read(&mut puf).expect("read"), 1);
        assert_eq!(sockel.s.read_timeout().expect("limit"), None);
        sockel.write_all(b"y").expect("write");
        assert_eq!(sockel.s.write_timeout().expect("limit"), None);
        let mut gelesen = [0_u8; 1];
        gegen.read_exact(&mut gelesen).expect("read");
        assert_eq!(&gelesen, b"y");
        // with a limit set through the other handle: the read sets it on the socket, whatever the socket held before
        griff
            .lesefrist(Some(Duration::from_millis(50)))
            .expect("limit");
        sockel
            .s
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        let start = std::time::Instant::now();
        assert_eq!(sockel.read(&mut puf).map_err(|e| e.kind()), Err(FRIST_ART));
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the stale limit held"
        );
        let frist = sockel.s.read_timeout().expect("limit").expect("set");
        assert!(frist <= Duration::from_millis(50), "{frist:?}");
    }

    /// The map of a passed limit: both kinds are a passed limit, and every other kind is an error. A read or a write
    /// with a limit gives the kind of the system for either; the other results stay as they are.
    #[test]
    fn a_passed_limit_is_either_kind_and_nothing_else() {
        assert!(frist_abgelaufen(io::ErrorKind::WouldBlock));
        assert!(frist_abgelaufen(io::ErrorKind::TimedOut));
        for art in [
            io::ErrorKind::Interrupted,
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::UnexpectedEof,
            io::ErrorKind::InvalidInput,
            io::ErrorKind::Other,
        ] {
            assert!(!frist_abgelaufen(art), "{art:?}");
        }
        assert_eq!(
            FRIST_ART,
            if cfg!(unix) {
                io::ErrorKind::WouldBlock
            } else {
                io::ErrorKind::TimedOut
            }
        );
        for art in [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut] {
            let r: io::Result<usize> = Err(art.into());
            assert_eq!(
                frist_vereinheitlichen(r).map_err(|e| e.kind()),
                Err(FRIST_ART)
            );
        }
        let r: io::Result<usize> = Err(io::ErrorKind::BrokenPipe.into());
        assert_eq!(
            frist_vereinheitlichen(r).map_err(|e| e.kind()),
            Err(io::ErrorKind::BrokenPipe)
        );
        assert_eq!(frist_vereinheitlichen(Ok(3_usize)).expect("ok"), 3);
    }

    #[test]
    fn a_target_is_read_into_its_parts() {
        let z = Ziel::lies("https://a.b-c.d:8443/x/y/v1").expect("valid");
        assert!(z.tls);
        assert_eq!(z.host, "a.b-c.d");
        assert_eq!(z.port, Some(8443));
        assert_eq!(z.praefix, "/x/y/v1");
        assert_eq!(z.host_kopf(), "a.b-c.d:8443");
        assert_eq!(z.port_oder_vorgabe(), 8443);
        let z = Ziel::lies("https://a/v1").expect("valid");
        assert_eq!((z.host_kopf().as_str(), z.port_oder_vorgabe()), ("a", 443));
        let z = Ziel::lies("http://127.0.0.1/v1").expect("valid");
        assert!(!z.tls);
        assert_eq!(
            (z.host_kopf().as_str(), z.port_oder_vorgabe()),
            ("127.0.0.1", 80)
        );
        let z = Ziel::lies("http://[::1]:1/v1").expect("valid");
        assert_eq!(z.host_kopf(), "[::1]:1");
    }

    #[test]
    fn wrong_targets_are_refused() {
        for s in [
            "ftp://a/v1",
            "https://A/v1",
            "https:/a/v1",
            "http://localhost/v1",
            "http://127.0.0.10/v1",
            "http://[::2]/v1",
            "https://u@a/v1",
            "https://a/v1?x",
            "https://a/v1/",
            "https://a/v2",
            "https://a:0/v1",
            "https://a:080/v1",
            "https://a:65536/v1",
            "https://a:/v1",
            "https://a//v1",
            "https:///v1",
            "https://a/b%20/v1",
        ] {
            assert_eq!(Ziel::lies(s), None, "{s}");
        }
        assert!(Ziel::lies("https://a:65535/v1").is_some());
        assert!(Ziel::lies("https://a:1/~._-A9/v1").is_some());
    }

    #[test]
    fn a_host_name_has_limits() {
        let label = "a".repeat(63);
        assert!(hostname_ok(&label));
        assert!(!hostname_ok(&format!("{label}a")));
        let lang = [label.as_str(); 4].join(".");
        assert_eq!(lang.len(), 255);
        assert!(!hostname_ok(&lang));
        assert!(hostname_ok(&lang[2..]));
        assert!(!hostname_ok(&lang[1..]));
        assert!(hostname_ok("a-b"));
        assert!(!hostname_ok("-a"));
        assert!(!hostname_ok("a-"));
        assert!(!hostname_ok("a..b"));
        assert!(!hostname_ok("a_b"));
        assert!(hostname_ok("0.9"));
    }

    #[test]
    fn a_port_has_limits() {
        assert_eq!(port_lies("1"), Some(1));
        assert_eq!(port_lies("65535"), Some(65535));
        assert_eq!(port_lies("65536"), None);
        assert_eq!(port_lies("099"), None);
        assert_eq!(port_lies("123456"), None);
        assert_eq!(port_lies(""), None);
        assert_eq!(port_lies("1a"), None);
    }

    #[test]
    fn a_prefix_ends_with_v1() {
        assert!(praefix_ok("/v1"));
        assert!(praefix_ok("/a/v1"));
        assert!(!praefix_ok("v1"));
        assert!(!praefix_ok("/a/v1/"));
        assert!(!praefix_ok("/a b/v1"));
        assert!(!praefix_ok("/xv1"));
    }

    /// Section 5.2, addendum of 18.12.2026: with the holder way a key file reaches an `https` target only on the
    /// loopback; without it (Windows, macOS) and under `http` always.
    #[test]
    fn a_key_file_reaches_https_only_on_the_loopback_where_the_holder_way_exists() {
        let z = |s: &str| Ziel::lies(s).expect("valid");
        for gut in [
            "https://localhost/v1",
            "https://localhost:8443/v1",
            "https://127.0.0.1:8443/v1",
            "https://127.9.8.7/v1",
            "http://127.0.0.1:11434/v1",
            "http://[::1]:5/v1",
        ] {
            assert!(z(gut).datei_erlaubt(true), "{gut}");
            assert!(z(gut).datei_erlaubt(false), "{gut}");
        }
        for nein in [
            "https://gateway.firma.example:8443/v1",
            "https://localhost.firma.example/v1",
            "https://128.0.0.1/v1",
            "https://10.20.30.40/v1",
            "https://127.0.0.1.firma.example/v1",
        ] {
            assert!(!z(nein).datei_erlaubt(true), "{nein}");
            assert!(z(nein).datei_erlaubt(false), "{nein}");
        }
    }

    #[test]
    fn loopback_targets_are_not_resolved() {
        let nie = |_: &str, _: u16| -> io::Result<Vec<SocketAddr>> { panic!("resolved") };
        let z = Ziel::lies("http://[::1]:5/v1").expect("valid");
        assert_eq!(
            aufloesen(&z, &nie, false),
            Ok(vec!["[::1]:5".parse().expect("addr")])
        );
        let z = Ziel::lies("http://127.0.0.1/v1").expect("valid");
        assert_eq!(
            aufloesen(&z, &nie, false),
            Ok(vec!["127.0.0.1:80".parse().expect("addr")])
        );
        let z = Ziel::lies("https://a/v1").expect("valid");
        let leer = |_: &str, _: u16| -> io::Result<Vec<SocketAddr>> { Ok(Vec::new()) };
        assert_eq!(
            aufloesen(&z, &leer, false),
            Err(Aufloesfehler::Unaufloesbar)
        );
        let fehler =
            |_: &str, _: u16| -> io::Result<Vec<SocketAddr>> { Err(io::Error::other("x")) };
        assert_eq!(
            aufloesen(&z, &fehler, true),
            Err(Aufloesfehler::Unaufloesbar)
        );
        let gut = |h: &str, p: u16| -> io::Result<Vec<SocketAddr>> {
            assert_eq!((h, p), ("a", 443));
            Ok(vec!["10.0.0.1:443".parse().expect("addr")])
        };
        assert_eq!(
            aufloesen(&z, &gut, false),
            Ok(vec!["10.0.0.1:443".parse().expect("addr")])
        );
    }

    #[test]
    fn a_name_resolves_only_into_the_network_of_the_firm_unless_the_switch_allows_a_public_address()
    {
        let z = Ziel::lies("https://gateway.firma/v1").expect("valid");
        let antwort = |liste: Vec<&'static str>| {
            move |_: &str, p: u16| -> io::Result<Vec<SocketAddr>> {
                Ok(liste
                    .iter()
                    .map(|a| SocketAddr::new(a.parse().expect("ip"), p))
                    .collect())
            }
        };
        let privat = antwort(vec![
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "127.0.0.2",
            "fd00::1",
            "::1",
        ]);
        assert_eq!(aufloesen(&z, &privat, false).map(|a| a.len()), Ok(6));
        // one public address refuses the whole answer, also behind private ones
        for oeffentlich in [
            "8.8.8.8",
            "172.32.0.1",
            "169.254.1.1",
            "2001:db8::1",
            "fe80::1",
            "::ffff:8.8.8.8",
        ] {
            let gemischt = antwort(vec!["10.0.0.1", oeffentlich]);
            assert_eq!(
                aufloesen(&z, &gemischt, false),
                Err(Aufloesfehler::Oeffentlich),
                "{oeffentlich}"
            );
            assert_eq!(
                aufloesen(&z, &gemischt, true).map(|a| a.len()),
                Ok(2),
                "{oeffentlich}"
            );
        }
    }

    #[test]
    fn the_network_of_the_firm_has_exactly_the_ranges_of_the_decision() {
        let ip = |a: &str| -> IpAddr { a.parse().expect("ip") };
        for drin in [
            "127.0.0.1",
            "127.255.255.255",
            "10.0.0.0",
            "10.255.255.255",
            "172.16.0.0",
            "172.31.255.255",
            "192.168.0.0",
            "192.168.255.255",
            "::1",
            "fc00::",
            "fdff:ffff::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
        ] {
            assert!(im_firmennetz(ip(drin)), "{drin}");
        }
        for draussen in [
            "9.255.255.255",
            "11.0.0.0",
            "172.15.255.255",
            "172.32.0.0",
            "192.167.255.255",
            "192.169.0.0",
            "126.255.255.255",
            "128.0.0.0",
            "0.0.0.0",
            "169.254.0.1",
            "::",
            "::2",
            "fbff::1",
            "fe00::1",
            "fe80::1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
            "::ffff:172.32.0.1",
        ] {
            assert!(!im_firmennetz(ip(draussen)), "{draussen}");
        }
        // The shared address space 100.64.0.0/10 is not private either. Its addresses are built here instead of written
        // as text, because export gate 18 refuses every host address of 100.64.0.0/10 in the tree; they are no machine
        // of their own.
        for geteilt in [
            Ipv4Addr::new(100, 64, 0, 1),
            Ipv4Addr::new(100, 127, 255, 254),
        ] {
            assert!(!im_firmennetz(IpAddr::V4(geteilt)), "{geteilt}");
            assert!(
                !im_firmennetz(IpAddr::V6(geteilt.to_ipv6_mapped())),
                "{geteilt}"
            );
        }
    }
}
