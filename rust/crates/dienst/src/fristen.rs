//! The sockets of the service with a time limit, through `frist` (the rule of that crate): a signal never ends a read early.
//!
//! - [`Nachsichtig`]: a socket whose limit the system may refuse. macOS refuses `SO_RCVTIMEO` on a socket after `shutdown`
//!   and on one whose peer has closed (`EINVAL`); the read then gives the data or the end at once, so the refusal is no reason
//!   to stop.
//! - [`Kanal`]: a connection of `peerkanal`. Its reads keep `EINTR` as [`io::ErrorKind::Interrupted`] (`lesefehler` of
//!   `peerkanal`), so that [`frist::Strom`] tries it again; the reads go through unchanged.
//! - [`Takt`]: a limit of the same length for each read (the time limit of a read, not the end of a whole exchange); the
//!   writes go to the socket without a limit, as before.

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

use frist::{Sockel, Strom};

/// A socket whose limit the system may refuse (see the module documentation); the refusal leaves the last limit set.
#[cfg(unix)]
pub(crate) struct Nachsichtig<S>(pub(crate) S);

#[cfg(unix)]
impl<S: Read> Read for Nachsichtig<S> {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(puffer)
    }
}

#[cfg(unix)]
impl<S: Write> Write for Nachsichtig<S> {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.0.write(daten)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(unix)]
impl<S: Sockel> Sockel for Nachsichtig<S> {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        let _ = self.0.frist_setzen(lesen, d);
        Ok(())
    }
}

/// A connection of `peerkanal` as a [`Sockel`] (see the module documentation). Its write side has no limit: the kernel
/// restarts a write without one.
pub(crate) struct Kanal(RefCell<peerkanal::Verbindung>);

impl Kanal {
    pub(crate) fn neu(v: peerkanal::Verbindung) -> Self {
        Self(RefCell::new(v))
    }
}

impl Read for Kanal {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.0.get_mut().read(puffer)
    }
}

impl Write for Kanal {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.0.get_mut().write(daten)
    }

    /// A connection of `peerkanal` has nothing to flush (its `flush` is `Ok(())`).
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Sockel for Kanal {
    fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
        if lesen {
            self.0.borrow_mut().lesefrist(Some(d));
        }
        Ok(())
    }
}

/// Each read of `S` within `takt` from its start, again after `EINTR` (a [`Strom`] whose end moves with each read); the
/// writes go to `S` itself.
pub(crate) struct Takt<S> {
    strom: Strom<S>,
    takt: Duration,
}

impl<S> Takt<S> {
    pub(crate) fn neu(s: S, takt: Duration) -> Self {
        Self {
            strom: Strom::mit_frist(s, takt),
            takt,
        }
    }
}

impl<S: Sockel> Read for Takt<S> {
    fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
        self.strom.ende_setzen(Instant::now() + self.takt);
        self.strom.read(puffer)
    }
}

impl<S: Write> Write for Takt<S> {
    fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
        self.strom.innen_mut().write(daten)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.strom.innen_mut().flush()
    }
}

// `cfg(test)` on its own line: cargo-mutants leaves a module with it out
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::ErrorKind;

    /// A stand-in socket: reads give `daten`, writes and flushes are counted, each limit is recorded; `verweigert` refuses
    /// every limit.
    #[derive(Default)]
    struct Probe {
        daten: Vec<u8>,
        geschrieben: Vec<u8>,
        geleert: usize,
        fristen: RefCell<Vec<(bool, Duration)>>,
        verweigert: bool,
        gelesen: Cell<usize>,
    }

    impl Read for Probe {
        fn read(&mut self, puffer: &mut [u8]) -> io::Result<usize> {
            self.gelesen.set(self.gelesen.get() + 1);
            let n = self.daten.len().min(puffer.len());
            puffer[..n].copy_from_slice(&self.daten[..n]);
            self.daten.drain(..n);
            Ok(n)
        }
    }

    impl Write for Probe {
        fn write(&mut self, daten: &[u8]) -> io::Result<usize> {
            self.geschrieben.extend_from_slice(daten);
            Ok(daten.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.geleert += 1;
            Ok(())
        }
    }

    impl Sockel for Probe {
        fn frist_setzen(&self, lesen: bool, d: Duration) -> io::Result<()> {
            if self.verweigert {
                return Err(ErrorKind::InvalidInput.into());
            }
            self.fristen.borrow_mut().push((lesen, d));
            Ok(())
        }
    }

    #[cfg(unix)]
    #[test]
    fn nachsichtig_reicht_alles_durch_und_eine_verweigerte_frist_ist_kein_fehler() {
        let mut n = Nachsichtig(Probe {
            daten: b"ab".to_vec(),
            ..Probe::default()
        });
        let d = Duration::from_millis(30);
        n.frist_setzen(true, d).expect("limit");
        n.frist_setzen(false, d * 2).expect("limit");
        assert_eq!(*n.0.fristen.borrow(), [(true, d), (false, d * 2)]);
        n.write_all(b"xy").expect("write");
        n.flush().expect("flush");
        let mut b = [0_u8; 4];
        assert_eq!(n.read(&mut b).expect("read"), 2);
        assert_eq!(
            (&b[..2], &n.0.geschrieben[..], n.0.geleert),
            (&b"ab"[..], &b"xy"[..], 1)
        );
        n.0.verweigert = true;
        n.frist_setzen(true, d)
            .expect("a refused limit is no fault");
        assert_eq!(n.0.fristen.borrow().len(), 2);
    }

    #[test]
    fn takt_gibt_jedem_lesen_seine_frist_und_schreibt_ohne_frist() {
        let takt = Duration::from_millis(40);
        let mut t = Takt::neu(
            Probe {
                daten: b"abcd".to_vec(),
                ..Probe::default()
            },
            takt,
        );
        // longer than the limit: each read starts its own
        std::thread::sleep(takt * 2);
        let mut b = [0_u8; 2];
        assert_eq!(t.read(&mut b).expect("read after the first limit"), 2);
        std::thread::sleep(takt * 2);
        assert_eq!(t.read(&mut b).expect("read after the second limit"), 2);
        t.write_all(b"xy").expect("write");
        t.flush().expect("flush");
        let p = t.strom.innen();
        assert_eq!(
            (&p.geschrieben[..], p.geleert, p.gelesen.get()),
            (&b"xy"[..], 1, 2)
        );
        let fristen = p.fristen.borrow();
        assert_eq!(fristen.len(), 2, "{fristen:?}");
        assert!(
            fristen
                .iter()
                .all(|&(lesen, d)| lesen && d <= takt && d > takt / 2),
            "{fristen:?}"
        );
    }
}
