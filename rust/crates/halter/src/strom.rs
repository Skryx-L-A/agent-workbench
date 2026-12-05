//! The stream of one connection to the holder (section 3), on every system: under Unix the socket (`UnixStream`), under Windows a
//! connection of the pipe (`peerkanal::Verbindung`). The server reads its lines with a time limit and waits in the open stream
//! (`modell.strom` after the 101) for bytes from both sides; how it waits is the business of the stream.
//!
//! Two ways of waiting exist. The socket waits as before under Linux: in the open stream both sides are non-blocking and `poll`
//! waits for them ([`Warten::Poll`]). A pipe has no `poll`; there both sides read with a short time limit ([`TAKT`]) one after the
//! other, and the end of the limit only means "nothing yet" ([`Warten::Takt`]).

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::ziel::Leitung;

/// The limit of one read on each side while a stream of a pipe is open (way [`Warten::Takt`]).
pub const TAKT: Duration = Duration::from_millis(20);

/// How the open stream waits for bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warten {
    /// Both sides non-blocking, `poll` on both (the socket under Unix).
    Poll,
    /// Both sides with the read limit [`TAKT`], one after the other (the pipe, and any stream without `poll`).
    Takt,
}

impl Warten {
    /// `true` for a read on an open stream that only has nothing yet: `WouldBlock` and `Interrupted`, with [`Warten::Takt`]
    /// also `TimedOut` (the end of the limit under Windows). Every other error ends the stream.
    #[must_use]
    pub fn nur_warten(self, art: io::ErrorKind) -> bool {
        matches!(art, io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted)
            || (self == Warten::Takt && art == io::ErrorKind::TimedOut)
    }

    /// The side of the target while a stream is open (`an`) or after it (`!an`): with [`Warten::Poll`] non-blocking, with
    /// [`Warten::Takt`] each read with the limit [`TAKT`].
    ///
    /// # Errors
    /// The error of the socket.
    pub fn ziel_offen(self, l: &dyn Leitung, an: bool) -> io::Result<()> {
        match self {
            Warten::Poll => l.tcp().set_nonblocking(an),
            Warten::Takt => l.sockel().lesefrist(an.then_some(TAKT)),
        }
    }
}

/// One connection to the holder.
pub trait Strom: Read + Write {
    /// How the open stream waits on this stream.
    const WARTEN: Warten;

    /// The limit of every following read, `None` for none. A zero limit is refused (as `set_read_timeout`).
    ///
    /// # Errors
    /// The error of the system.
    fn lesefrist(&mut self, frist: Option<Duration>) -> io::Result<()>;

    /// The stream while a stream of `modell.strom` is open (`an`) or after it (`!an`): with [`Warten::Poll`] non-blocking, with
    /// [`Warten::Takt`] each read with the limit [`TAKT`].
    ///
    /// # Errors
    /// The error of the system.
    fn offen(&mut self, an: bool) -> io::Result<()>;

    /// Waits up to one second until the target `ziel` or this stream has bytes ([`Warten::Poll`]); with [`Warten::Takt`] the
    /// reads themselves wait, and this returns at once.
    fn warten(&mut self, ziel: &TcpStream);
}

#[cfg(unix)]
impl Strom for std::os::unix::net::UnixStream {
    const WARTEN: Warten = Warten::Poll;

    fn lesefrist(&mut self, frist: Option<Duration>) -> io::Result<()> {
        self.set_read_timeout(frist)
    }

    fn offen(&mut self, an: bool) -> io::Result<()> {
        self.set_nonblocking(an)
    }

    fn warten(&mut self, ziel: &TcpStream) {
        use rustix::event::{PollFd, PollFlags, poll};
        let mut fds = [
            PollFd::new(ziel, PollFlags::IN),
            PollFd::new(&*self, PollFlags::IN),
        ];
        let warte = rustix::time::Timespec {
            tv_sec: 1,
            tv_nsec: 0,
        };
        let _ = poll(&mut fds, Some(&warte));
    }
}

/// A stream that waits by [`Warten::Takt`]: the pipe under Windows (`peerkanal::Verbindung`), and in the tests a socket that
/// behaves like a pipe, so that the way of the pipe runs on every system.
pub struct Takt<S>(pub S);

/// The read limit of a stream of the way [`Warten::Takt`].
pub trait Lesefrist {
    /// Sets the limit of every following read, `None` for none.
    ///
    /// # Errors
    /// The error of the system.
    fn frist_setzen(&mut self, frist: Option<Duration>) -> io::Result<()>;
}

#[cfg(unix)]
impl Lesefrist for std::os::unix::net::UnixStream {
    fn frist_setzen(&mut self, frist: Option<Duration>) -> io::Result<()> {
        self.set_read_timeout(frist)
    }
}

// The limit of a connection of the pipe (`peerkanal::Verbindung`, under Windows) stands in `sys/windows.rs`.

impl<S: Read> Read for Takt<S> {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(puffer)
    }
}

impl<S: Write> Write for Takt<S> {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.0.write(daten)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<S: Read + Write + Lesefrist> Strom for Takt<S> {
    const WARTEN: Warten = Warten::Takt;

    fn lesefrist(&mut self, frist: Option<Duration>) -> io::Result<()> {
        if frist.is_some_and(|d| d.is_zero()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a limit of zero",
            ));
        }
        self.0.frist_setzen(frist)
    }

    fn offen(&mut self, an: bool) -> io::Result<()> {
        self.0.frist_setzen(an.then_some(TAKT))
    }

    fn warten(&mut self, _ziel: &TcpStream) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_warten_je_weise() {
        for w in [Warten::Poll, Warten::Takt] {
            assert!(w.nur_warten(io::ErrorKind::WouldBlock));
            assert!(w.nur_warten(io::ErrorKind::Interrupted));
            for art in [
                io::ErrorKind::ConnectionReset,
                io::ErrorKind::BrokenPipe,
                io::ErrorKind::UnexpectedEof,
                io::ErrorKind::Other,
            ] {
                assert!(!w.nur_warten(art), "{w:?} {art:?}");
            }
        }
        assert!(!Warten::Poll.nur_warten(io::ErrorKind::TimedOut));
        assert!(Warten::Takt.nur_warten(io::ErrorKind::TimedOut));
    }

    #[cfg(unix)]
    #[test]
    fn takt_setzt_die_lesefrist() {
        let (a, mut b) = std::os::unix::net::UnixStream::pair().expect("pair");
        let mut t = Takt(a);
        assert!(t.lesefrist(Some(Duration::ZERO)).is_err());
        t.offen(true).expect("open");
        assert_eq!(t.0.read_timeout().expect("limit"), Some(TAKT));
        let mut puffer = [0u8; 4];
        let e = t.read(&mut puffer).expect_err("nothing yet");
        assert!(Warten::Takt.nur_warten(e.kind()), "{e:?}");
        b.write_all(b"ab").expect("write");
        assert_eq!(t.read(&mut puffer).expect("read"), 2);
        t.offen(false).expect("closed");
        assert_eq!(t.0.read_timeout().expect("limit"), None);
        t.lesefrist(Some(Duration::from_millis(7))).expect("limit");
        assert_eq!(
            t.0.read_timeout().expect("limit"),
            Some(Duration::from_millis(7))
        );
        t.write_all(b"x").expect("write");
        t.flush().expect("flush");
        let mut eins = [0u8; 1];
        // a limit, so that a write that sends nothing ends the test red instead of hanging it
        b.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("limit");
        b.read_exact(&mut eins).expect("read");
        assert_eq!(&eins, b"x");
        // `write` reports the bytes it wrote, not a fixed one
        assert_eq!(t.write(b"abc").expect("write"), 3);
    }

    /// A stream that records what `Takt` hands on, and refuses the flush.
    struct Spur {
        geschrieben: Vec<u8>,
        geleert: usize,
    }

    impl Read for Spur {
        fn read(&mut self, _puffer: &mut [u8]) -> io::Result<usize> {
            Ok(0)
        }
    }

    impl Write for Spur {
        fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
            self.geschrieben.extend_from_slice(daten);
            Ok(daten.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.geleert += 1;
            Err(io::Error::other("flush refused"))
        }
    }

    impl Lesefrist for Spur {
        fn frist_setzen(&mut self, _frist: Option<Duration>) -> io::Result<()> {
            Ok(())
        }
    }

    /// `Takt` hands the flush to the stream and gives its answer back (an error stays an error).
    #[test]
    fn takt_reicht_flush_und_write_weiter() {
        let mut t = Takt(Spur {
            geschrieben: Vec::new(),
            geleert: 0,
        });
        assert_eq!(t.write(b"hallo").expect("write"), 5);
        assert_eq!(t.0.geschrieben, b"hallo");
        let e = t.flush().expect_err("the flush of the stream failed");
        assert_eq!(e.to_string(), "flush refused");
        assert_eq!(t.0.geleert, 1);
    }

    /// The limit of the socket way: set, read back, and removed again with `None`.
    #[cfg(unix)]
    #[test]
    fn lesefrist_des_sockets_wird_gesetzt() {
        use std::os::unix::net::UnixStream;
        let (mut a, _b) = UnixStream::pair().expect("pair");
        assert_eq!(a.read_timeout().expect("limit"), None);
        Strom::lesefrist(&mut a, Some(Duration::from_millis(250))).expect("limit");
        assert_eq!(
            a.read_timeout().expect("limit"),
            Some(Duration::from_millis(250))
        );
        Strom::lesefrist(&mut a, None).expect("no limit");
        assert_eq!(a.read_timeout().expect("limit"), None);
        assert!(Strom::lesefrist(&mut a, Some(Duration::ZERO)).is_err());
    }

    /// A TCP pair on the loopback: `(client, server side)`.
    #[cfg(unix)]
    fn tcp_paar() -> (TcpStream, TcpStream) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let c = TcpStream::connect(l.local_addr().expect("addr")).expect("connect");
        let (s, _) = l.accept().expect("accept");
        (c, s)
    }

    /// The wait of the socket way (`poll`, up to one second): with nothing to read on either side it lasts about a second; with
    /// a byte on the stream or on the target it returns at once.
    #[cfg(unix)]
    #[test]
    fn warten_wartet_bis_zu_einer_sekunde_und_kehrt_bei_bytes_zurueck() {
        use std::os::unix::net::UnixStream;
        use std::time::Instant;
        let (ziel, ziel_gegen) = tcp_paar();
        let (mut a, mut b) = UnixStream::pair().expect("pair");
        let t0 = Instant::now();
        Strom::warten(&mut a, &ziel);
        let leer = t0.elapsed();
        assert!(
            leer >= Duration::from_millis(800) && leer < Duration::from_millis(3000),
            "nothing to read: {leer:?}"
        );
        b.write_all(b"x").expect("write");
        let t1 = Instant::now();
        Strom::warten(&mut a, &ziel);
        assert!(t1.elapsed() < Duration::from_millis(500), "byte on stream");
        let mut eins = [0u8; 1];
        a.read_exact(&mut eins).expect("read");
        let mut gegen = ziel_gegen;
        gegen.write_all(b"y").expect("write");
        let t2 = Instant::now();
        Strom::warten(&mut a, &ziel);
        assert!(t2.elapsed() < Duration::from_millis(500), "byte on target");
    }
}
