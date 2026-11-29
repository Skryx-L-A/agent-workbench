//! The sockets of the bridge with a time limit, through `frist` (the rule of that crate): a signal never ends a read early.
//!
//! [`Nachsichtig`] is a socket whose limit the system may refuse: macOS refuses a timeout on a socket whose peer has closed
//! (`EINVAL`); the read then gives the data or the end at once, so the refusal is no reason to stop. The refusal leaves the
//! last limit set. Implemented for the socket to the service and for the connection of the browser.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use frist::Sockel;

use crate::sys::UnixStream;

/// A socket whose limit the system may refuse (see the module documentation).
pub(crate) struct Nachsichtig<S>(pub(crate) S);

impl<S: Read> Read for Nachsichtig<S> {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(puffer)
    }
}

impl<S: Write> Write for Nachsichtig<S> {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.0.write(daten)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Sockel for Nachsichtig<&mut UnixStream> {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        let _ = if lesen {
            self.0.set_read_timeout(Some(d))
        } else {
            self.0.set_write_timeout(Some(d))
        };
        Ok(())
    }
}

impl Sockel for Nachsichtig<&mut TcpStream> {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        let _ = if lesen {
            self.0.set_read_timeout(Some(d))
        } else {
            self.0.set_write_timeout(Some(d))
        };
        Ok(())
    }
}

// `cfg(test)` on its own line: cargo-mutants leaves a module with it out
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    /// Writes and flushes, counted.
    #[derive(Default)]
    struct Zaehler {
        geschrieben: Vec<u8>,
        geleert: usize,
    }

    impl Write for Zaehler {
        fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
            self.geschrieben.extend_from_slice(daten);
            Ok(daten.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.geleert += 1;
            Ok(())
        }
    }

    #[test]
    fn writes_and_flushes_go_through() {
        let mut n = Nachsichtig(Zaehler::default());
        n.write_all(b"xy").expect("write");
        n.flush().expect("flush");
        assert_eq!((&n.0.geschrieben[..], n.0.geleert), (&b"xy"[..], 1));
    }

    #[test]
    fn the_unix_socket_takes_the_limit_of_its_side_and_a_refusal_is_no_fault() {
        let (mut leser, mut schreiber) = UnixStream::pair().expect("pair");
        let (lesefrist, schreibfrist) = (Duration::from_millis(1500), Duration::from_millis(2500));
        let huelle = Nachsichtig(&mut leser);
        huelle.frist_setzen(true, lesefrist).expect("read limit");
        huelle
            .frist_setzen(false, schreibfrist)
            .expect("write limit");
        // a limit of zero is refused by the system; the last limit stays
        huelle.frist_setzen(true, Duration::ZERO).expect("no fault");
        huelle
            .frist_setzen(false, Duration::ZERO)
            .expect("no fault");
        assert_eq!(
            (
                leser.read_timeout().expect("get"),
                leser.write_timeout().expect("get")
            ),
            (Some(lesefrist), Some(schreibfrist))
        );
        schreiber.write_all(b"ab").expect("write");
        let mut b = [0_u8; 2];
        Nachsichtig(&mut leser).read_exact(&mut b).expect("read");
        assert_eq!(&b, b"ab");
    }

    #[test]
    fn the_tcp_socket_takes_the_limit_of_its_side_and_a_refusal_is_no_fault() {
        let hoerer = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let mut leser = TcpStream::connect(hoerer.local_addr().expect("addr")).expect("connect");
        let (mut schreiber, _) = hoerer.accept().expect("accept");
        let (lesefrist, schreibfrist) = (Duration::from_millis(1500), Duration::from_millis(2500));
        let huelle = Nachsichtig(&mut leser);
        huelle.frist_setzen(true, lesefrist).expect("read limit");
        huelle
            .frist_setzen(false, schreibfrist)
            .expect("write limit");
        huelle.frist_setzen(true, Duration::ZERO).expect("no fault");
        huelle
            .frist_setzen(false, Duration::ZERO)
            .expect("no fault");
        assert_eq!(
            (
                leser.read_timeout().expect("get"),
                leser.write_timeout().expect("get")
            ),
            (Some(lesefrist), Some(schreibfrist))
        );
        schreiber.write_all(b"ab").expect("write");
        let mut b = [0_u8; 2];
        Nachsichtig(&mut leser).read_exact(&mut b).expect("read");
        assert_eq!(&b, b"ab");
    }
}
