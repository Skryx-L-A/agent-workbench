//! A socket with a time limit that a signal never ends early (contract in `README.md` of this crate).
//!
//! A socket with a read or write limit (`SO_RCVTIMEO`, `SO_SNDTIMEO`) gives `EINTR` on a signal even under `SA_RESTART`
//! (signal(7)). Under Linux it is enough that another thread of the same process starts a child with `posix_spawn` (what
//! `std::process::Command` does) and the child ends: `SIGCHLD` reaches the reading thread although no handler is set
//! (measured). A socket without a limit does not see it; the kernel restarts the call.
//!
//! [`Strom`] lies around such a socket and holds one end in time for all its calls. Before each read and each write it sets
//! the time left until that end as the limit of the socket ([`Sockel`]); a call that `EINTR` interrupted
//! ([`io::ErrorKind::Interrupted`]) is tried again while time is left; when the time is up, the call ends with
//! [`io::ErrorKind::TimedOut`] and the socket is not asked again. Every other result comes back at once and unchanged, the
//! end of the limit inside the socket too (`WouldBlock` under Unix, `TimedOut` under Windows). A TLS stream on top of a
//! [`Strom`] never sees `EINTR` either, its handshake included.
//!
//! The crate has no dependency, starts no thread and has no `unsafe`. Every loop ends at the end in time. The test help
//! [`testhilfe`] (feature `testhilfe`, never in a delivered build) starts threads and children for reproductions.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
#[cfg(unix)]
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::time::{Duration, Instant};

#[cfg(feature = "testhilfe")]
pub mod testhilfe;

/// The time left until `ende`, `None` when it is up (a rest of zero is up as well: a socket takes no limit of zero).
#[must_use]
pub fn rest(ende: Instant) -> Option<Duration> {
    ende.checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
}

/// A socket whose reads and writes take a time limit. Implemented for [`TcpStream`] and `UnixStream` (Unix), for shared
/// references to both (a socket read and written through two references) and for every `&mut` of a [`Sockel`]. A stand-in
/// of a test, or a wrapper of a crate around its socket, implements it as well.
pub trait Sockel: Read + Write {
    /// Sets the limit of the reads (`lesen`) or of the writes to `d`; `d` is never zero.
    ///
    /// # Errors
    ///
    /// The error of the socket when it takes no limit; [`Strom`] then returns it without the call.
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()>;
}

impl Sockel for TcpStream {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        if lesen {
            self.set_read_timeout(Some(d))
        } else {
            self.set_write_timeout(Some(d))
        }
    }
}

impl Sockel for &TcpStream {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        (**self).frist_setzen(lesen, d)
    }
}

#[cfg(unix)]
impl Sockel for UnixStream {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        if lesen {
            self.set_read_timeout(Some(d))
        } else {
            self.set_write_timeout(Some(d))
        }
    }
}

#[cfg(unix)]
impl Sockel for &UnixStream {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        (**self).frist_setzen(lesen, d)
    }
}

/// A datagram socket as a [`Sockel`]: a read is one `recv`, a write one `send`, both on a connected socket
/// (`UnixDatagram::connect` or `UnixDatagram::pair`). A read through [`Strom`] then waits for one datagram within the time
/// left, and `EINTR` is no end of the wait. Flushing does nothing: a datagram leaves with its `send`.
#[cfg(unix)]
#[derive(Debug, Clone, Copy)]
pub struct Datagramm<'a>(pub &'a UnixDatagram);

#[cfg(unix)]
impl Read for Datagramm<'_> {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.0.recv(puffer)
    }
}

#[cfg(unix)]
impl Write for Datagramm<'_> {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.0.send(daten)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
impl Sockel for Datagramm<'_> {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        if lesen {
            self.0.set_read_timeout(Some(d))
        } else {
            self.0.set_write_timeout(Some(d))
        }
    }
}

impl<S: Sockel> Sockel for &mut S {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        (**self).frist_setzen(lesen, d)
    }
}

/// A socket with one end in time for all its reads and writes (see the crate documentation). The end can be moved
/// ([`Strom::ende_setzen`]), for example once per message of a connection that lives longer than one limit.
#[derive(Debug)]
pub struct Strom<S> {
    s: S,
    ende: Instant,
}

impl<S> Strom<S> {
    /// `s` with the end `ende` for every read and write.
    pub fn neu(s: S, ende: Instant) -> Strom<S> {
        Strom { s, ende }
    }

    /// `s` with the end `frist` from now.
    pub fn mit_frist(s: S, frist: Duration) -> Strom<S> {
        Strom::neu(s, Instant::now() + frist)
    }

    /// The end in time of the reads and writes.
    pub fn ende(&self) -> Instant {
        self.ende
    }

    /// Moves the end in time of the next reads and writes to `ende`.
    pub fn ende_setzen(&mut self, ende: Instant) {
        self.ende = ende;
    }

    /// The socket below, for its address or a shutdown; a read or write on it has no protection of this adapter.
    pub fn innen(&self) -> &S {
        &self.s
    }

    /// The socket below, mutable (see [`Strom::innen`]).
    pub fn innen_mut(&mut self) -> &mut S {
        &mut self.s
    }

    /// The socket below; the limit of its last read and write stays set on it.
    pub fn zerlegen(self) -> S {
        self.s
    }
}

impl<S: Sockel> Strom<S> {
    /// `f` on the socket with the time left as the limit of the reads (`lesen`) or of the writes, again after `EINTR`.
    fn versuchen<T>(
        &mut self,
        lesen: bool,
        mut f: impl FnMut(&mut S) -> io::Result<T>,
    ) -> io::Result<T> {
        loop {
            let r = rest(self.ende).ok_or(io::ErrorKind::TimedOut)?;
            match self.s.frist_setzen(lesen, r) {
                Ok(()) => {}
                // macOS refuses a limit with EINVAL once the other side has closed; the call then returns at once
                Err(e) if frist_abgelehnt(&e) => {}
                Err(e) => return Err(e),
            }
            match f(&mut self.s) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                x => return x,
            }
        }
    }
}

/// Whether the system refused a limit with `EINVAL` (22 under Linux, macOS and the BSDs). macOS does that for
/// `SO_RCVTIMEO` on a Unix socket once the other side has closed (measured; a TCP and a datagram socket take the limit
/// then); a read or write then returns at once, so [`Strom`] makes the call all the same. Only an error of the system counts: an error that a
/// wrapper builds itself (`InvalidInput` for a limit of zero) has no number and still comes back without the call.
fn frist_abgelehnt(e: &io::Error) -> bool {
    cfg!(unix) && e.raw_os_error() == Some(22)
}

impl<S: Sockel> Read for Strom<S> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.versuchen(true, |s| s.read(b))
    }
}

impl<S: Sockel> Write for Strom<S> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.versuchen(false, |s| s.write(b))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.versuchen(false, Write::flush)
    }
}

/// A TCP connection to the first of `adressen` that takes it before `ende`, as a [`Strom`] with that end. Each try gets
/// the time left as its limit (`TcpStream::connect_timeout`, which tries its wait again after `EINTR` itself).
///
/// # Errors
///
/// [`io::ErrorKind::TimedOut`] when the time is up before a try, the error of the last try when none connected, and
/// [`io::ErrorKind::InvalidInput`] for an empty list.
pub fn verbinden(adressen: &[SocketAddr], ende: Instant) -> io::Result<Strom<TcpStream>> {
    let mut letzter = io::Error::new(io::ErrorKind::InvalidInput, "no address to connect to");
    for a in adressen {
        let r = rest(ende).ok_or(io::ErrorKind::TimedOut)?;
        match TcpStream::connect_timeout(a, r) {
            Ok(s) => return Ok(Strom::neu(s, ende)),
            Err(e) => letzter = e,
        }
    }
    Err(letzter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A socket that gives `EINTR` `je` times before each read, write and flush and counts the limits that were set; a
    /// read after them gives `fehler` when it is set, a setting of a limit gives `setzfehler` when it is set.
    struct Gestoert {
        je: usize,
        noch: usize,
        fehler: Option<io::ErrorKind>,
        setzfehler: Option<io::ErrorKind>,
        /// A setting of a limit gives this error of the system (its number) when it is set.
        setz_os: Option<i32>,
        daten: Vec<u8>,
        geschrieben: Vec<u8>,
        geleert: usize,
        aufrufe: usize,
        lesefristen: Cell<usize>,
        schreibfristen: Cell<usize>,
        groesste: Cell<Duration>,
    }

    impl Gestoert {
        fn neu(je: usize, daten: &[u8]) -> Gestoert {
            Gestoert {
                je,
                noch: je,
                fehler: None,
                setzfehler: None,
                setz_os: None,
                daten: daten.to_vec(),
                geschrieben: Vec::new(),
                geleert: 0,
                aufrufe: 0,
                lesefristen: Cell::new(0),
                schreibfristen: Cell::new(0),
                groesste: Cell::new(Duration::ZERO),
            }
        }

        /// `Err(EINTR)` while interruptions are left for this call, else the next call gets its `je` again.
        fn stoeren(&mut self) -> io::Result<()> {
            self.aufrufe += 1;
            if self.noch > 0 {
                self.noch -= 1;
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.noch = self.je;
            Ok(())
        }
    }

    impl Read for Gestoert {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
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
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.stoeren()?;
            self.geschrieben.extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.stoeren()?;
            self.geleert += 1;
            Ok(())
        }
    }

    impl Sockel for Gestoert {
        fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
            if let Some(k) = self.setzfehler {
                return Err(k.into());
            }
            if let Some(n) = self.setz_os {
                return Err(io::Error::from_raw_os_error(n));
            }
            // a real socket refuses a limit of zero as well
            if d.is_zero() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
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
    fn the_rest_is_the_time_left_and_none_when_it_is_up() {
        let jetzt = Instant::now();
        assert_eq!(rest(jetzt), None);
        if let Some(vorher) = jetzt.checked_sub(Duration::from_secs(1)) {
            assert_eq!(rest(vorher), None);
        }
        let r = rest(jetzt + Duration::from_secs(5)).expect("time left");
        assert!(
            r > Duration::from_secs(4) && r <= Duration::from_secs(5),
            "{r:?}"
        );
    }

    #[test]
    fn eintr_before_a_read_a_write_and_a_flush_never_ends_the_call_while_time_is_left() {
        let ende = Instant::now() + Duration::from_secs(2);
        let mut s = Strom::neu(Gestoert::neu(3, b"antwort"), ende);
        s.write_all(b"frage").expect("write");
        s.flush().expect("flush");
        // each call is tried 4 times, and each try sets the limit of its side again
        assert_eq!(
            (s.innen().schreibfristen.get(), s.innen().lesefristen.get()),
            (8, 0)
        );
        let mut b = [0_u8; 16];
        let n = s.read(&mut b).expect("read");
        assert_eq!(&b[..n], b"antwort");
        let g = s.innen();
        assert_eq!(g.geschrieben, b"frage");
        assert_eq!(g.geleert, 1);
        assert_eq!((g.schreibfristen.get(), g.lesefristen.get()), (8, 4));
        assert_eq!(g.aufrufe, 12);
        assert!(g.groesste.get() <= Duration::from_secs(2));
        assert!(g.groesste.get() > Duration::from_secs(1));
    }

    #[test]
    fn lasting_eintr_ends_with_timed_out_at_the_limit_and_not_before() {
        let t = Instant::now();
        let mut s = Strom::neu(
            Gestoert::neu(usize::MAX, b"antwort"),
            t + Duration::from_millis(50),
        );
        let fehler = s.read(&mut [0_u8; 8]).expect_err("no time left");
        assert_eq!(fehler.kind(), io::ErrorKind::TimedOut);
        let dauer = t.elapsed();
        assert!(
            dauer >= Duration::from_millis(50) && dauer < Duration::from_secs(2),
            "{dauer:?}"
        );
        assert!(s.innen().groesste.get() <= Duration::from_millis(50));
        let fehler = s.write(b"frage").expect_err("no time left");
        assert_eq!(fehler.kind(), io::ErrorKind::TimedOut);
        let fehler = s.flush().expect_err("no time left");
        assert_eq!(fehler.kind(), io::ErrorKind::TimedOut);
        // a socket whose time is up is never asked again
        let (lesen, schreiben, aufrufe) = (
            s.innen().lesefristen.get(),
            s.innen().schreibfristen.get(),
            s.innen().aufrufe,
        );
        assert!(s.read(&mut [0_u8; 8]).is_err());
        assert!(s.write(b"x").is_err());
        assert_eq!(
            (
                s.innen().lesefristen.get(),
                s.innen().schreibfristen.get(),
                s.innen().aufrufe
            ),
            (lesen, schreiben, aufrufe)
        );
    }

    #[test]
    fn another_fault_comes_back_at_once_and_unchanged() {
        let t = Instant::now();
        let mut kaputt = Gestoert::neu(2, b"");
        kaputt.fehler = Some(io::ErrorKind::ConnectionReset);
        let mut k = Strom::neu(kaputt, t + Duration::from_secs(5));
        let fehler = k.read(&mut [0_u8; 8]).expect_err("reset");
        assert_eq!(fehler.kind(), io::ErrorKind::ConnectionReset);
        assert_eq!(k.innen().lesefristen.get(), 3);
        // the end of the limit inside the socket is no interruption either
        k.innen_mut().fehler = Some(io::ErrorKind::WouldBlock);
        k.innen_mut().je = 0;
        k.innen_mut().noch = 0;
        let fehler = k.read(&mut [0_u8; 8]).expect_err("limit of the socket");
        assert_eq!(fehler.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(k.innen().lesefristen.get(), 4);
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_socket_that_takes_no_limit_is_not_read() {
        let mut g = Gestoert::neu(0, b"antwort");
        g.setzfehler = Some(io::ErrorKind::InvalidInput);
        let mut s = Strom::mit_frist(g, Duration::from_secs(2));
        let fehler = s.read(&mut [0_u8; 8]).expect_err("no limit");
        assert_eq!(fehler.kind(), io::ErrorKind::InvalidInput);
        let fehler = s.write(b"frage").expect_err("no limit");
        assert_eq!(fehler.kind(), io::ErrorKind::InvalidInput);
        let g = s.zerlegen();
        assert_eq!(g.aufrufe, 0);
        assert_eq!(g.geschrieben, b"");
    }

    /// `EINVAL` of the system when the limit is set (macOS after the other side closed): the call is made all the same,
    /// once; any other error of the system, and an error a wrapper builds, still comes back without the call.
    #[cfg(unix)]
    #[test]
    fn a_limit_the_system_refuses_with_einval_does_not_stop_the_call() {
        let mut g = Gestoert::neu(0, b"antwort");
        g.setz_os = Some(22);
        let mut s = Strom::mit_frist(g, Duration::from_secs(2));
        let mut b = [0_u8; 16];
        assert_eq!(s.read(&mut b).expect("read"), 7);
        assert_eq!(&b[..7], b"antwort");
        assert_eq!(s.write(b"frage").expect("write"), 5);
        let g = s.zerlegen();
        assert_eq!(g.geschrieben, b"frage");
        for n in [9, 13, 38, 57] {
            let mut g = Gestoert::neu(0, b"antwort");
            g.setz_os = Some(n);
            let mut s = Strom::mit_frist(g, Duration::from_secs(2));
            let fehler = s.read(&mut [0_u8; 8]).expect_err("another error");
            assert_eq!(fehler.raw_os_error(), Some(n));
            assert_eq!(s.zerlegen().aufrufe, 0, "error {n}");
        }
    }

    /// Under Windows the number 22 is `ERROR_BAD_COMMAND`, not `EINVAL`: a limit refused with it comes back without the
    /// call, like every other error of the system there.
    #[cfg(windows)]
    #[test]
    fn under_windows_the_number_22_is_no_einval_and_stops_the_call() {
        for n in [9, 13, 22, 38, 57] {
            let mut g = Gestoert::neu(0, b"antwort");
            g.setz_os = Some(n);
            let mut s = Strom::mit_frist(g, Duration::from_secs(2));
            let fehler = s.read(&mut [0_u8; 8]).expect_err("an error of the system");
            assert_eq!(fehler.raw_os_error(), Some(n));
            let fehler = s.write(b"frage").expect_err("an error of the system");
            assert_eq!(fehler.raw_os_error(), Some(n));
            let g = s.zerlegen();
            assert_eq!(g.aufrufe, 0, "error {n}");
            assert_eq!(g.geschrieben, b"", "error {n}");
        }
    }

    /// The other side closed (contract, point 5 of `Strom`): a read through the adapter gives `Ok(0)`, the end, on every
    /// system, also where the system refuses the limit then (macOS).
    #[cfg(unix)]
    #[test]
    fn after_the_other_side_closed_a_read_gives_its_end() {
        let (s, drin) = UnixStream::pair().expect("pair");
        drop(drin);
        let mut strom = Strom::mit_frist(&s, Duration::from_secs(2));
        assert_eq!(strom.read(&mut [0_u8; 8]).expect("unix: the end"), 0);
        let (s, drin) = paar();
        drop(drin);
        let mut strom = Strom::mit_frist(&s, Duration::from_secs(2));
        match strom.read(&mut [0_u8; 8]) {
            Ok(n) => assert_eq!(n, 0, "tcp: the end"),
            Err(e) => assert_eq!(e.kind(), io::ErrorKind::ConnectionReset, "tcp: {e:?}"),
        }
    }

    #[test]
    fn a_new_end_gives_new_time_to_a_socket_whose_time_was_up() {
        let t = Instant::now();
        let mut s = Strom::neu(Gestoert::neu(0, b"antwort"), t);
        assert_eq!(s.ende(), t);
        let fehler = s.read(&mut [0_u8; 8]).expect_err("time up");
        assert_eq!(fehler.kind(), io::ErrorKind::TimedOut);
        let neu = Instant::now() + Duration::from_secs(2);
        s.ende_setzen(neu);
        assert_eq!(s.ende(), neu);
        let mut b = [0_u8; 8];
        assert_eq!(s.read(&mut b).expect("read"), 7);
        // the end from `mit_frist` lies the limit ahead of now
        let vorher = Instant::now();
        let m = Strom::mit_frist(Gestoert::neu(0, b""), Duration::from_secs(3));
        assert!(m.ende() >= vorher + Duration::from_secs(3));
        assert!(m.ende() <= Instant::now() + Duration::from_secs(3));
    }

    #[test]
    fn a_mutable_reference_sets_the_limits_of_its_socket() {
        let mut g = Gestoert::neu(1, b"antwort");
        {
            let mut s = Strom::mit_frist(&mut g, Duration::from_secs(2));
            let mut b = [0_u8; 8];
            assert_eq!(s.read(&mut b).expect("read"), 7);
            s.write_all(b"x").expect("write");
        }
        assert_eq!((g.lesefristen.get(), g.schreibfristen.get()), (2, 2));
    }

    /// A connected pair on the loopback: the side of the reader and the side of the server.
    fn paar() -> (TcpStream, TcpStream) {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let s = TcpStream::connect(hoerer.local_addr().expect("addr")).expect("connect");
        let (drin, _) = hoerer.accept().expect("accept");
        (s, drin)
    }

    #[test]
    fn a_tcp_socket_takes_the_limit_of_its_side() {
        let (s, _drin) = paar();
        let d = Duration::from_millis(1500);
        s.frist_setzen(true, d).expect("read limit");
        assert_eq!(s.read_timeout().expect("get"), Some(d));
        assert_eq!(s.write_timeout().expect("get"), None);
        let e = Duration::from_millis(2500);
        <&TcpStream as Sockel>::frist_setzen(&&s, false, e).expect("write limit");
        assert_eq!(s.write_timeout().expect("get"), Some(e));
        assert_eq!(s.read_timeout().expect("get"), Some(d));
        <&TcpStream as Sockel>::frist_setzen(&&s, true, e).expect("read limit");
        assert_eq!(s.read_timeout().expect("get"), Some(e));
        s.frist_setzen(false, d).expect("write limit");
        assert_eq!(s.write_timeout().expect("get"), Some(d));
    }

    #[cfg(unix)]
    #[test]
    fn a_unix_socket_takes_the_limit_of_its_side() {
        let (s, _drin) = UnixStream::pair().expect("pair");
        let d = Duration::from_millis(1500);
        s.frist_setzen(true, d).expect("read limit");
        assert_eq!(s.read_timeout().expect("get"), Some(d));
        assert_eq!(s.write_timeout().expect("get"), None);
        let e = Duration::from_millis(2500);
        <&UnixStream as Sockel>::frist_setzen(&&s, false, e).expect("write limit");
        assert_eq!(s.write_timeout().expect("get"), Some(e));
        assert_eq!(s.read_timeout().expect("get"), Some(d));
        <&UnixStream as Sockel>::frist_setzen(&&s, true, e).expect("read limit");
        assert_eq!(s.read_timeout().expect("get"), Some(e));
        s.frist_setzen(false, d).expect("write limit");
        assert_eq!(s.write_timeout().expect("get"), Some(d));
    }

    #[cfg(unix)]
    #[test]
    fn a_datagram_socket_takes_the_limit_of_its_side() {
        let (s, _drin) = UnixDatagram::pair().expect("pair");
        let d = Duration::from_millis(1500);
        Datagramm(&s).frist_setzen(true, d).expect("read limit");
        assert_eq!(s.read_timeout().expect("get"), Some(d));
        assert_eq!(s.write_timeout().expect("get"), None);
        let e = Duration::from_millis(2500);
        Datagramm(&s).frist_setzen(false, e).expect("write limit");
        assert_eq!(s.write_timeout().expect("get"), Some(e));
        assert_eq!(s.read_timeout().expect("get"), Some(d));
    }

    /// One `read` through [`Strom`] is one datagram, one `write` one `send`; with nothing to read the read ends at the
    /// end of its time (`WouldBlock` of the socket or `TimedOut` of the adapter), never later than the safety limit.
    #[cfg(unix)]
    #[test]
    fn a_datagram_goes_through_the_adapter_whole_and_ends_at_its_limit() {
        let (s, drin) = UnixDatagram::pair().expect("pair");
        // safety limits: the adapter sets its own on `s` before each call, so the read without data ends at its 200 ms;
        // a limit that was not set ends at 3 s instead, and the check of the time below fails
        s.set_read_timeout(Some(Duration::from_secs(3)))
            .expect("limit");
        drin.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("limit");
        let mut strom = Strom::mit_frist(Datagramm(&s), Duration::from_secs(5));
        assert_eq!(strom.write(b"frage").expect("send"), 5);
        strom.flush().expect("flush");
        let mut b = [0_u8; 16];
        assert_eq!(drin.recv(&mut b).expect("recv"), 5);
        assert_eq!(&b[..5], b"frage");
        drin.send(b"eins").expect("send");
        drin.send(b"zwei!").expect("send");
        assert_eq!(strom.read(&mut b).expect("first"), 4);
        assert_eq!(&b[..4], b"eins");
        assert_eq!(strom.read(&mut b).expect("second"), 5);
        assert_eq!(&b[..5], b"zwei!");
        let t = Instant::now();
        let mut kurz = Strom::mit_frist(Datagramm(&s), Duration::from_millis(200));
        let fehler = kurz.read(&mut b).expect_err("nothing to read");
        assert!(
            matches!(
                fehler.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ),
            "{fehler:?}"
        );
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    }

    #[test]
    fn a_real_socket_reads_writes_and_ends_at_its_limit() {
        let (s, mut drin) = paar();
        // safety limits: the adapter sets its own on `s` before each call; `drin` never waits longer than 5 s
        s.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("limit");
        drin.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("limit");
        let mut strom = Strom::mit_frist(s, Duration::from_secs(5));
        strom.write_all(b"frage").expect("write");
        strom.flush().expect("flush");
        let mut b = [0_u8; 5];
        drin.read_exact(&mut b).expect("read");
        assert_eq!(&b, b"frage");
        drin.write_all(b"antwort").expect("write");
        let mut a = [0_u8; 7];
        strom.read_exact(&mut a).expect("read");
        assert_eq!(&a, b"antwort");
        // a silent server: the read ends with the limit of the socket, after the time left and not before
        let t = Instant::now();
        strom.ende_setzen(t + Duration::from_millis(300));
        let fehler = strom.read(&mut a).expect_err("silent");
        let dauer = t.elapsed();
        assert!(
            matches!(
                fehler.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ),
            "{fehler:?}"
        );
        assert!(
            dauer >= Duration::from_millis(250) && dauer < Duration::from_secs(3),
            "{dauer:?}"
        );
        let s = strom.zerlegen();
        assert!(s.read_timeout().expect("get").is_some());
    }

    #[test]
    fn connect_takes_the_first_address_that_answers() {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let gut = hoerer.local_addr().expect("addr");
        // port 0 never takes a connection
        let schlecht: SocketAddr = "127.0.0.1:0".parse().expect("addr");
        let ende = Instant::now() + Duration::from_secs(5);
        let s = verbinden(&[schlecht, gut], ende).expect("connect");
        assert_eq!(s.ende(), ende);
        assert_eq!(s.innen().peer_addr().expect("peer"), gut);
        let (drin, _) = hoerer.accept().expect("accept");
        assert_eq!(
            drin.peer_addr().expect("peer"),
            s.innen().local_addr().expect("local")
        );
        // no address that answers: the error of the last try
        let fehler = verbinden(&[schlecht], ende).expect_err("refused");
        assert_ne!(fehler.kind(), io::ErrorKind::TimedOut);
        assert_ne!(fehler.kind(), io::ErrorKind::InvalidInput);
        // no address at all
        let fehler = verbinden(&[], ende).expect_err("empty");
        assert_eq!(fehler.kind(), io::ErrorKind::InvalidInput);
        // no time left: no try, even at an address that would answer
        let fehler = verbinden(&[gut], Instant::now()).expect_err("time up");
        assert_eq!(fehler.kind(), io::ErrorKind::TimedOut);
        hoerer.set_nonblocking(true).expect("nonblocking");
        assert_eq!(
            hoerer.accept().expect_err("no connection").kind(),
            io::ErrorKind::WouldBlock
        );
    }
}
