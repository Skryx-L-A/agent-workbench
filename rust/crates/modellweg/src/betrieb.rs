//! The common running part of every mode: places of connection threads, the places of work, the tear-down at the end,
//! the blocked protocol after a failed append, and the clock of the lines.

use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// At most this many requests in work at once in mode 1.
pub const PARALLEL_MAX: usize = 8;
/// At most this many tunnels open at once in mode 2. The CLI keeps several connections and a stream open together; on
/// 24.11.2026 the limit of 8 was measured as too small.
pub const TUNNEL_MAX: usize = 32;
/// At most this many connections are served at once; further ones wait in the queue of the socket.
pub const FAEDEN_MAX: usize = 64;

// A connection over the limit needs a thread of its own to get its 429. If a limit were not below the number of threads,
// that connection would wait in the queue of the socket and get no answer.
const _: () = assert!(PARALLEL_MAX < FAEDEN_MAX);
const _: () = assert!(TUNNEL_MAX < FAEDEN_MAX);

/// The stream of one connection of the harness: a Unix socket under Unix, a TCP connection on the own session port under
/// Windows (contract 8, section 17a.3, addendum E1). Both have the methods this crate uses (`try_clone`, `shutdown`, the read
/// limit, `Read` and `Write` on a reference, and `frist::Sockel`).
#[cfg(unix)]
pub type Harness = std::os::unix::net::UnixStream;
/// The stream of one connection of the harness (see the Unix form).
#[cfg(windows)]
pub type Harness = std::net::TcpStream;

/// A clock in milliseconds since 1970 (in production the system time).
pub type Uhr = Box<dyn Fn() -> i64 + Send + Sync>;

/// A service of one mode.
pub trait Server: Send + Sync {
    /// Serves one connection of the harness up to its end.
    fn bediene(&self, harness: Harness);
    /// The common running part.
    fn betrieb(&self) -> &Betrieb;
}

/// Tears one connection down from another thread.
pub(crate) struct Abbruch {
    pub(crate) harness: Harness,
    /// Set before the shutdown: from then on the sheath refuses every read and write, whatever the system does with the
    /// shutdown (on macOS it has no effect on a stream whose other side already shut down its writing half).
    gerissen: Arc<AtomicBool>,
    pub(crate) ziel: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl Abbruch {
    pub(crate) fn reissen(&self) {
        self.gerissen.store(true, Ordering::SeqCst);
        let _ = self.harness.shutdown(std::net::Shutdown::Both);
        if let Some(f) = self
            .ziel
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            f();
        }
    }

    /// Whether the own end (or another tear-down of this process) tore this connection down.
    pub(crate) fn gerissen(&self) -> bool {
        self.gerissen.load(Ordering::SeqCst)
    }

    /// The stream of the harness in the sheath that this tear-down locks.
    pub(crate) fn huelle(&self, strom: Harness) -> Huelle {
        let lesefrist = Arc::new(Mutex::new(strom.read_timeout().ok().flatten()));
        Huelle {
            strom: Arc::new(strom),
            gerissen: Arc::clone(&self.gerissen),
            lesefrist,
        }
    }

    /// Sets the way to tear the connection to the target down; at the end of the process at once.
    pub(crate) fn setze_ziel(&self, betrieb: &Betrieb, f: Box<dyn Fn() + Send + Sync>) {
        *self.ziel.lock().unwrap_or_else(PoisonError::into_inner) = Some(f);
        if betrieb.ende.load(Ordering::SeqCst) {
            self.reissen();
        }
    }
}

/// The stream of the harness: after the tear-down every read and write is refused with `BrokenPipe`, so the lock does
/// not depend on what `shutdown` does on the system. Every write place of a connection goes through it, also the TLS
/// stream over it in mode 2.
///
/// Each read has its own limit ([`Huelle::lesefrist`]) and runs through [`frist::Strom`] with it: a read that a signal
/// interrupted (`EINTR`) is tried again while its limit lasts, and a limit that ran out is `WouldBlock` as before. A
/// socket with a time limit gives `EINTR` on a signal even under `SA_RESTART` (signal(7)); under Linux a child that another
/// thread starts is enough. The TLS stream of mode 2 lies on top of the sheath, so its handshake never sees it either.
/// The writes keep no limit, as before.
///
/// The limit per handle (contract 8, section 6, addendum "Frist je Griff"; OPEN 43): every handle of a sheath works on
/// the one socket object, never on a duplicate of the system, and every read and write sets its limit on that socket
/// right before it; without a limit it clears the limit of its direction. The shared limit is only a wish. Under Windows
/// a duplicate (`try_clone` of the system) does not share the limit with the original, so a limit set or cleared on one
/// handle would not hold for another.
pub(crate) struct Huelle {
    /// The one socket object of every handle of this sheath.
    strom: Arc<Harness>,
    gerissen: Arc<AtomicBool>,
    /// The wished limit of each read, shared by every handle on the same stream.
    lesefrist: Arc<Mutex<Option<Duration>>>,
}

impl Huelle {
    fn pruefen(&self) -> io::Result<()> {
        if self.gerissen.load(Ordering::SeqCst) {
            Err(io::ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }

    /// A second handle on the same socket object (no duplicate of the system), locked by the same tear-down and with the
    /// same wished limit. It does not fail; the result keeps the form of `try_clone`.
    #[cfg(any(target_os = "linux", all(windows, target_env = "gnu"), all(test, unix)))]
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the form of try_clone stays for the callers"
    )]
    pub(crate) fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            strom: Arc::clone(&self.strom),
            gerissen: Arc::clone(&self.gerissen),
            lesefrist: Arc::clone(&self.lesefrist),
        })
    }

    /// Shuts the stream down itself, past the lock: this is the end of the connection, not a write.
    pub(crate) fn shutdown(&self, wie: std::net::Shutdown) -> io::Result<()> {
        self.strom.shutdown(wie)
    }

    /// Sets the limit of each read, `None` for none; it holds for every handle on the same stream. `None` also clears it on
    /// the socket at once; every read sets its own limit before it all the same.
    ///
    /// # Errors
    /// `InvalidInput` for a limit of zero, as `set_read_timeout`; the error of the socket for `None`.
    pub(crate) fn lesefrist(&self, frist: Option<Duration>) -> io::Result<()> {
        if frist.is_some_and(|d| d.is_zero()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a limit of zero",
            ));
        }
        if frist.is_none() {
            self.strom.set_read_timeout(None)?;
        }
        *self
            .lesefrist
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = frist;
        Ok(())
    }
}

impl Read for Huelle {
    /// The lock is checked before and after the read: a tear-down while the read waits ends it with the shutdown,
    /// and the system reports that as an end of the stream or a passed deadline. It is neither, so the read fails.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.pruefen()?;
        let frist = *self
            .lesefrist
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let s: &Harness = &self.strom;
        let gelesen = match frist {
            Some(d) => frist::Strom::mit_frist(s, d).read(buf),
            None => s.set_read_timeout(None).and_then(|()| {
                let mut s = s;
                s.read(buf)
            }),
        };
        self.pruefen()?;
        gelesen.map_err(frist_als_wouldblock)
    }
}

/// A limit that ran out is `WouldBlock`, the one kind of error that a TLS stream on top tries again: `frist::Strom` ends
/// with `TimedOut` when a signal broke the read and its limit was over by then (and a socket under Windows ends its own
/// limit with `TimedOut`). Passed on as it is, OpenSSL takes it for a failed read, and every later read of that TLS
/// stream fails. Only the kind changes, not the time: the read still ends at its limit, and every caller takes both kinds
/// as a passed limit (`ziel::frist_abgelaufen`); a TLS handshake ends with `HandshakeError::WouldBlock` as before.
fn frist_als_wouldblock(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::TimedOut {
        io::ErrorKind::WouldBlock.into()
    } else {
        e
    }
}

impl Write for Huelle {
    /// A write has no limit: it clears the limit of its direction on the socket right before it.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pruefen()?;
        let mut s: &Harness = &self.strom;
        s.set_write_timeout(None)?;
        s.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.pruefen()?;
        (&*self.strom).flush()
    }
}

/// The common running state.
pub struct Betrieb {
    pub(crate) uhr: Uhr,
    laufend: AtomicUsize,
    pub(crate) protokoll_kaputt: AtomicBool,
    ende: AtomicBool,
    abbrueche: Mutex<Vec<(u64, Arc<Abbruch>)>>,
    naechste: AtomicU64,
    faeden: Mutex<usize>,
    faden_frei: Condvar,
}

/// A place among those in work; dropping it frees the place.
pub(crate) struct Platz<'a>(&'a AtomicUsize);

impl Drop for Platz<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// One registered connection; dropping it takes it out of the tear-down list.
pub(crate) struct Anmeldung<'a> {
    betrieb: &'a Betrieb,
    id: u64,
    pub(crate) abbruch: Arc<Abbruch>,
}

impl Drop for Anmeldung<'_> {
    fn drop(&mut self) {
        let id = self.id;
        self.betrieb
            .abbrueche
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|(n, _)| *n != id);
    }
}

impl Betrieb {
    /// A fresh state with the clock of the lines.
    #[must_use]
    pub fn neu(uhr: Uhr) -> Self {
        Self {
            uhr,
            laufend: AtomicUsize::new(0),
            protokoll_kaputt: AtomicBool::new(false),
            ende: AtomicBool::new(false),
            abbrueche: Mutex::new(Vec::new()),
            naechste: AtomicU64::new(0),
            faeden: Mutex::new(0),
            faden_frei: Condvar::new(),
        }
    }

    /// One of the `grenze` places ([`PARALLEL_MAX`] in mode 1, [`TUNNEL_MAX`] in mode 2), or `None`.
    pub(crate) fn platz(&self, grenze: usize) -> Option<Platz<'_>> {
        self.laufend
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < grenze).then_some(n + 1)
            })
            .ok()
            .map(|_| Platz(&self.laufend))
    }

    /// Registers a connection for the tear-down; torn down at once after the end began.
    pub(crate) fn anmelden(&self, harness: &Harness) -> Option<Anmeldung<'_>> {
        let abbruch = Arc::new(Abbruch {
            harness: harness.try_clone().ok()?,
            gerissen: Arc::new(AtomicBool::new(false)),
            ziel: Mutex::new(None),
        });
        let id = self.naechste.fetch_add(1, Ordering::SeqCst);
        self.abbrueche
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, Arc::clone(&abbruch)));
        if self.ende.load(Ordering::SeqCst) {
            abbruch.reissen();
        }
        Some(Anmeldung {
            betrieb: self,
            id,
            abbruch,
        })
    }

    /// How many connections are registered for the tear-down (for the tests of the registration).
    #[cfg(all(test, unix))]
    pub(crate) fn angemeldet(&self) -> usize {
        self.abbrueche
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// End of the process: every running connection is torn down (each still writes its line), new ones too.
    pub fn abreissen_alle(&self) {
        self.ende.store(true, Ordering::SeqCst);
        for (_, a) in self
            .abbrueche
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            a.reissen();
        }
    }

    /// Waits at most `frist` until no connection is served any more; true if none is left.
    #[must_use]
    pub fn warte_leer(&self, frist: Duration) -> bool {
        let ende = Instant::now() + frist;
        let mut n = self.faeden.lock().unwrap_or_else(PoisonError::into_inner);
        while *n > 0 {
            let Some(rest) = ende.checked_duration_since(Instant::now()) else {
                return false;
            };
            n = self
                .faden_frei
                .wait_timeout(n, rest)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }
}

/// One running connection thread; dropping it frees its place.
pub struct Faden(Arc<dyn Server>);

impl Faden {
    /// Waits until fewer than [`FAEDEN_MAX`] connections are served and takes a place.
    #[must_use]
    pub fn nimm(server: Arc<dyn Server>) -> Self {
        {
            let b = server.betrieb();
            let mut n = b.faeden.lock().unwrap_or_else(PoisonError::into_inner);
            while *n >= FAEDEN_MAX {
                n = b.faden_frei.wait(n).unwrap_or_else(PoisonError::into_inner);
            }
            *n += 1;
        }
        Self(server)
    }

    /// Serves one connection with the place of this thread, then frees the place.
    pub fn bediene(self, harness: Harness) {
        self.0.bediene(harness);
    }
}

impl Drop for Faden {
    fn drop(&mut self) {
        let b = self.0.betrieb();
        let mut n = b.faeden.lock().unwrap_or_else(PoisonError::into_inner);
        *n -= 1;
        b.faden_frei.notify_all();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Betrieb, FAEDEN_MAX, PARALLEL_MAX, TUNNEL_MAX};
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    #[test]
    fn the_limits_of_the_modes() {
        assert_eq!(PARALLEL_MAX, 8);
        assert_eq!(TUNNEL_MAX, 32);
        assert_eq!(FAEDEN_MAX, 64);
        // A connection over the limit needs a thread of its own to get its 429.
        const { assert!(PARALLEL_MAX < FAEDEN_MAX) };
        const { assert!(TUNNEL_MAX < FAEDEN_MAX) };
    }

    #[test]
    fn thirty_two_tunnels_and_no_thirty_third() {
        let b = Betrieb::neu(Box::new(|| 0));
        let plaetze: Vec<_> = (0..TUNNEL_MAX)
            .map(|_| b.platz(TUNNEL_MAX).expect("a place"))
            .collect();
        assert!(b.platz(TUNNEL_MAX).is_none());
        // The limit of mode 1 counts the same places: with 32 in work no request is taken either.
        assert!(b.platz(PARALLEL_MAX).is_none());
        drop(plaetze);
        let acht: Vec<_> = (0..PARALLEL_MAX)
            .map(|_| b.platz(PARALLEL_MAX).expect("a place"))
            .collect();
        assert!(b.platz(PARALLEL_MAX).is_none());
        drop(acht);
        assert!(b.platz(TUNNEL_MAX).is_some());
    }

    /// The limit of the reads of the sheath: zero is refused, as by std; a read with a limit sets it on the socket, and
    /// a limit that ran out is `WouldBlock`; `None` clears it on the socket itself; a second handle shares it; a sheath
    /// keeps the limit its socket had before.
    #[test]
    fn the_limit_of_the_reads_of_the_sheath() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, mut fern) = UnixStream::pair().expect("pair");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        assert_eq!(
            huelle.lesefrist(Some(Duration::ZERO)).map_err(|e| e.kind()),
            Err(std::io::ErrorKind::InvalidInput)
        );
        let zweite = huelle.try_clone().expect("clone");
        zweite
            .lesefrist(Some(Duration::from_millis(50)))
            .expect("limit");
        let mut b = [0_u8; 4];
        assert_eq!(
            huelle.read(&mut b).map_err(|e| e.kind()),
            Err(std::io::ErrorKind::WouldBlock)
        );
        assert!(nah.read_timeout().expect("limit").is_some());
        zweite.lesefrist(None).expect("none");
        assert_eq!(nah.read_timeout().expect("limit"), None);
        fern.write_all(b"x").expect("write");
        assert_eq!(huelle.read(&mut b).expect("read without a limit"), 1);
        nah.set_read_timeout(Some(Duration::from_secs(3)))
            .expect("limit");
        let dritte = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        assert_eq!(
            *dritte.lesefrist.lock().expect("lock"),
            Some(Duration::from_secs(3))
        );
        drop((huelle, zweite, dritte, anm, nah));
    }

    /// The limit per handle (OPEN 43): every handle works on the one socket object, and every read and write sets its
    /// limit on it right before it, whatever the socket held before; without a limit the call clears it.
    #[test]
    fn each_call_of_the_sheath_sets_its_own_limit_on_the_one_socket() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, mut fern) = UnixStream::pair().expect("pair");
        fern.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        let griff = huelle.try_clone().expect("clone");
        assert!(std::sync::Arc::ptr_eq(&huelle.strom, &griff.strom));
        // without a limit: a stale limit on the socket is cleared by the call itself
        huelle
            .strom
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        huelle
            .strom
            .set_write_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        fern.write_all(b"x").expect("write");
        let mut puf = [0_u8; 4];
        assert_eq!(huelle.read(&mut puf).expect("read"), 1);
        assert_eq!(huelle.strom.read_timeout().expect("limit"), None);
        huelle.write_all(b"y").expect("write");
        assert_eq!(huelle.strom.write_timeout().expect("limit"), None);
        let mut gelesen = [0_u8; 1];
        fern.read_exact(&mut gelesen).expect("read");
        assert_eq!(&gelesen, b"y");
        // with a limit set through the other handle: the read sets it on the socket, whatever the socket held before
        griff
            .lesefrist(Some(Duration::from_millis(50)))
            .expect("limit");
        huelle
            .strom
            .set_read_timeout(Some(Duration::from_secs(30)))
            .expect("stale");
        let start = std::time::Instant::now();
        assert_eq!(
            huelle.read(&mut puf).map_err(|e| e.kind()),
            Err(std::io::ErrorKind::WouldBlock)
        );
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the stale limit held"
        );
        let frist = huelle.strom.read_timeout().expect("limit").expect("set");
        assert!(frist <= Duration::from_millis(50), "{frist:?}");
        drop((huelle, griff, anm, nah));
    }

    /// A key and a self-signed certificate for the test name `huelle.test` (as subject and as DNS name), valid for a day.
    #[cfg(target_os = "linux")]
    fn tls_zertifikat() -> (
        openssl::pkey::PKey<openssl::pkey::Private>,
        openssl::x509::X509,
    ) {
        use openssl::asn1::Asn1Time;
        use openssl::ec::{EcGroup, EcKey};
        use openssl::hash::MessageDigest;
        use openssl::nid::Nid;
        use openssl::pkey::PKey;
        use openssl::x509::extension::SubjectAlternativeName;
        use openssl::x509::{X509, X509NameBuilder};
        let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
        let k = PKey::from_ec_key(EcKey::generate(&gruppe).expect("key")).expect("pkey");
        let mut n = X509NameBuilder::new().expect("name");
        n.append_entry_by_text("CN", "huelle.test").expect("cn");
        let n = n.build();
        let mut z = X509::builder().expect("builder");
        z.set_version(2).expect("version");
        z.set_subject_name(&n).expect("subject");
        z.set_issuer_name(&n).expect("issuer");
        z.set_pubkey(&k).expect("pubkey");
        z.set_not_before(&Asn1Time::days_from_now(0).expect("time"))
            .expect("before");
        z.set_not_after(&Asn1Time::days_from_now(1).expect("time"))
            .expect("after");
        let san = SubjectAlternativeName::new()
            .dns("huelle.test")
            .build(&z.x509v3_context(None, None))
            .expect("san");
        z.append_extension(san).expect("extension");
        z.sign(&k, MessageDigest::sha256()).expect("sign");
        (k, z.build())
    }

    /// A TLS server over the sheath with key `k` and certificate `z`.
    #[cfg(target_os = "linux")]
    fn tls_annehmer_mit(
        k: &openssl::pkey::PKey<openssl::pkey::Private>,
        z: &openssl::x509::X509,
    ) -> openssl::ssl::SslAcceptor {
        use openssl::ssl::{SslAcceptor, SslMethod};
        let mut b =
            SslAcceptor::mozilla_intermediate_v5(SslMethod::tls_server()).expect("acceptor");
        b.set_private_key(k).expect("key");
        b.set_certificate(z).expect("certificate");
        b.build()
    }

    /// A TLS server over the sheath with a fresh key and certificate (for tests without a client).
    #[cfg(target_os = "linux")]
    fn tls_annehmer() -> openssl::ssl::SslAcceptor {
        let (k, z) = tls_zertifikat();
        tls_annehmer_mit(&k, &z)
    }

    /// A TLS client on `s` that checks the certificate of the other side (PEER) against `ca` as its only trusted
    /// certificate, and the host name against the test name `huelle.test`.
    #[cfg(target_os = "linux")]
    fn tls_klient(s: UnixStream, ca: &openssl::x509::X509) -> openssl::ssl::SslStream<UnixStream> {
        use openssl::ssl::{SslConnector, SslMethod, SslVerifyMode};
        use openssl::x509::store::X509StoreBuilder;
        let mut nur_ca = X509StoreBuilder::new().expect("store");
        nur_ca.add_cert(ca.clone()).expect("ca");
        let mut c = SslConnector::builder(SslMethod::tls_client()).expect("connector");
        c.set_cert_store(nur_ca.build());
        c.set_verify(SslVerifyMode::PEER);
        c.build()
            .connect("huelle.test", s)
            .expect("handshake of the client")
    }

    /// A read of the TLS stream over the sheath whose limit ran out ends with `WouldBlock` at that limit, and the TLS
    /// stream stays usable: the next read gets the bytes the other side sends later. A limit that is over before the read
    /// starts makes `frist::Strom` end with `TimedOut` without asking the socket, as after a signal that came when the
    /// limit was nearly over; passed on as `TimedOut`, OpenSSL took it for a failed read and every later read failed.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_passed_limit_leaves_the_tls_stream_over_the_sheath_usable() {
        use std::time::Instant;
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, fern) = UnixStream::pair().expect("pair");
        fern.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        huelle
            .lesefrist(Some(Duration::from_secs(5)))
            .expect("limit");
        let (los, warten) = std::sync::mpsc::channel::<()>();
        let (k, z) = tls_zertifikat();
        let ca = z.clone();
        let klient = std::thread::spawn(move || {
            let mut t = tls_klient(fern, &ca);
            warten.recv().expect("go");
            t.write_all(b"nach-der-frist").expect("write");
            t.flush().expect("flush");
            // keeps the connection open until the server has read
            let _ = warten.recv();
        });
        let Ok(mut tls) = tls_annehmer_mit(&k, &z).accept(huelle) else {
            panic!("handshake");
        };
        let mut b = [0_u8; 32];
        // a limit that is over before each read starts
        tls.get_ref()
            .lesefrist(Some(Duration::from_nanos(1)))
            .expect("limit");
        for _ in 0..5 {
            assert_eq!(
                tls.read(&mut b).map_err(|e| e.kind()),
                Err(std::io::ErrorKind::WouldBlock)
            );
        }
        // a silent other side: the read ends at its limit, not before and not much later
        tls.get_ref()
            .lesefrist(Some(Duration::from_millis(200)))
            .expect("limit");
        let start = Instant::now();
        assert_eq!(
            tls.read(&mut b).map_err(|e| e.kind()),
            Err(std::io::ErrorKind::WouldBlock)
        );
        let dauer = start.elapsed();
        assert!(
            dauer >= Duration::from_millis(150) && dauer < Duration::from_secs(5),
            "{dauer:?}"
        );
        tls.get_ref()
            .lesefrist(Some(Duration::from_secs(5)))
            .expect("limit");
        los.send(()).expect("go");
        let mut gelesen = [0_u8; 14];
        tls.read_exact(&mut gelesen)
            .expect("the TLS stream works after the passed limits");
        assert_eq!(&gelesen, b"nach-der-frist");
        drop(los);
        klient.join().expect("client");
        drop((tls, anm, nah));
    }

    /// A limit in the TLS handshake over the sheath ends the handshake with an error at that limit; it never goes round
    /// and round in `WouldBlock`: the other side sends nothing, and `accept` comes back once with an error.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_limit_in_the_tls_handshake_over_the_sheath_ends_it_with_an_error() {
        use std::time::Instant;
        let betrieb = Betrieb::neu(Box::new(|| 0));
        for frist in [Duration::from_nanos(1), Duration::from_millis(200)] {
            let (nah, fern) = UnixStream::pair().expect("pair");
            let anm = betrieb.anmelden(&nah).expect("registered");
            let huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
            huelle.lesefrist(Some(frist)).expect("limit");
            let start = Instant::now();
            let ergebnis = tls_annehmer().accept(huelle);
            let dauer = start.elapsed();
            assert!(
                matches!(ergebnis, Err(openssl::ssl::HandshakeError::WouldBlock(_))),
                "the handshake of a silent client must end with its limit: {frist:?}"
            );
            assert!(
                dauer >= frist.min(Duration::from_millis(150)) && dauer < Duration::from_secs(5),
                "{frist:?}: {dauer:?}"
            );
            drop((ergebnis, anm, nah, fern));
        }
    }

    #[test]
    fn a_finished_connection_leaves_the_tear_down_list() {
        let b = Betrieb::neu(Box::new(|| 0));
        let (x, _y) = UnixStream::pair().expect("pair");
        let erste = b.anmelden(&x).expect("registered");
        let zweite = b.anmelden(&x).expect("registered");
        assert_eq!(b.angemeldet(), 2);
        drop(erste);
        assert_eq!(b.angemeldet(), 1);
        drop(zweite);
        assert_eq!(b.angemeldet(), 0);
    }

    /// The lock sits in the sheath, not in `shutdown`: only the state is set here and `shutdown` is never called, so
    /// the test shows the lock on every system (on macOS `shutdown` has no effect after the other side shut down).
    #[test]
    fn a_torn_down_sheath_refuses_reading_and_writing() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, mut fern) = UnixStream::pair().expect("pair");
        fern.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        huelle.write_all(b"a").expect("before");
        huelle.flush().expect("flush before");
        anm.abbruch.gerissen.store(true, Ordering::SeqCst);
        let art = |r: std::io::Result<usize>| r.expect_err("refused").kind();
        let kaputt = std::io::ErrorKind::BrokenPipe;
        assert_eq!(art(huelle.write(b"b")), kaputt);
        assert_eq!(art(huelle.read(&mut [0; 4])), kaputt);
        assert_eq!(huelle.flush().expect_err("refused").kind(), kaputt);
        let mut zweite = huelle.try_clone().expect("clone");
        assert_eq!(art(zweite.write(b"c")), kaputt);
        drop((huelle, zweite, anm, nah));
        let mut gelesen = Vec::new();
        fern.read_to_end(&mut gelesen).expect("end");
        assert_eq!(gelesen, b"a");
    }

    #[test]
    fn tearing_down_sets_the_lock_before_the_shutdown() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, mut fern) = UnixStream::pair().expect("pair");
        fern.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        // The other side has shut its writing half down, as a harness does after its request.
        fern.shutdown(std::net::Shutdown::Write)
            .expect("half close");
        anm.abbruch.reissen();
        assert!(anm.abbruch.gerissen.load(Ordering::SeqCst));
        assert!(huelle.write_all(b"late").is_err());
        drop((huelle, anm, nah));
        let mut gelesen = Vec::new();
        fern.read_to_end(&mut gelesen).expect("end");
        assert_eq!(gelesen, Vec::<u8>::new());
    }

    /// A tear-down while a read waits: the shutdown ends the read as an end of the stream, and the sheath turns it into
    /// the refusal, so a reader never takes a tear-down for the end of the other side.
    #[test]
    fn a_tear_down_during_a_read_is_no_end_of_the_stream() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, _fern) = UnixStream::pair().expect("pair");
        nah.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        let leser = std::thread::spawn(move || huelle.read(&mut [0; 4]).map_err(|e| e.kind()));
        // the read waits in the system before the tear-down
        std::thread::sleep(Duration::from_millis(200));
        anm.abbruch.reissen();
        assert_eq!(
            leser.join().expect("reader"),
            Err(std::io::ErrorKind::BrokenPipe)
        );
        drop((anm, nah));
    }

    #[test]
    fn a_connection_registered_after_the_end_is_locked_at_once() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        betrieb.abreissen_alle();
        let (nah, _fern) = UnixStream::pair().expect("pair");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        assert!(huelle.write_all(b"x").is_err());
    }

    /// The shutdown of the sheath reaches the other side while another handle of the stream is still open.
    #[test]
    fn the_sheath_ends_the_connection_for_the_other_side() {
        let betrieb = Betrieb::neu(Box::new(|| 0));
        let (nah, mut fern) = UnixStream::pair().expect("pair");
        fern.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        let anm = betrieb.anmelden(&nah).expect("registered");
        let mut huelle = anm.abbruch.huelle(nah.try_clone().expect("clone"));
        huelle.write_all(b"a").expect("write");
        huelle.shutdown(std::net::Shutdown::Both).expect("shutdown");
        let mut gelesen = Vec::new();
        fern.read_to_end(&mut gelesen).expect("end");
        assert_eq!(gelesen, b"a");
        drop((huelle, anm, nah));
    }
}
