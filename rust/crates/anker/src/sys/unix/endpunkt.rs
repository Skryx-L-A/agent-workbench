//! The endpoint under Unix (contract, sections 3.6 and 8.1): a stream socket of the service account, the account of the
//! other end measured by the kernel before the first byte (Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED`), one line per
//! request and per answer.
//!
//! SECURITY, fail closed: when the kernel gives no uid, the service closes the connection without an answer and the
//! client counts the service as not genuine. Whether the caller runs in an enclosure is not measured here: that no
//! enclosure profile of the workbench reaches the folder of this socket is a duty of the profiles (contract, section 3.6).

use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::dienst::ZEILE_GRENZE;

/// The uid of the other end of a connected socket, or `None` (fail closed): Linux `SO_PEERCRED`, macOS `LOCAL_PEERCRED`,
/// any other Unix system no measured way. One function with the systems as blocks in its body, so that every mutant of it
/// also replaces the body the build machine compiles.
#[must_use]
pub fn peer_uid(strom: &UnixStream) -> Option<u32> {
    #[cfg(target_os = "linux")]
    let uid = rustix::net::sockopt::socket_peercred(strom)
        .ok()
        .map(|c| c.uid.as_raw());
    #[cfg(target_os = "macos")]
    let uid = {
        use nix::sys::socket::{getsockopt, sockopt};
        getsockopt(strom, sockopt::LocalPeerCred)
            .ok()
            .map(|c| c.uid())
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let uid = {
        let _ = strom;
        None
    };
    uid
}

/// The endpoint of the service: the listening socket, removed at the end only if it is still the own.
pub struct Endpunkt {
    /// The socket.
    pub hoerer: UnixListener,
    pfad: PathBuf,
    geraet: u64,
    inode: u64,
}

impl Endpunkt {
    /// Step 6 of the start: creates the socket `pfad` exclusively, mode 0666 set without following a link (finding N4
    /// of the review of the platform). Anything at the path, an orphaned socket or a link included, is `None`: nothing
    /// is removed, there is no fallback. The folder belongs to the setup.
    #[must_use]
    pub fn anlegen(pfad: &Path) -> Option<Endpunkt> {
        if std::fs::symlink_metadata(pfad)
            .map_or_else(|e| e.kind() != ErrorKind::NotFound, |_| true)
        {
            return None;
        }
        let hoerer = UnixListener::bind(pfad).ok()?;
        let m = std::fs::symlink_metadata(pfad).ok()?;
        let gut = m.file_type().is_socket() && socket_modus(pfad, m.dev(), m.ino()).is_ok();
        let e = Endpunkt {
            hoerer,
            pfad: pfad.to_path_buf(),
            geraet: m.dev(),
            inode: m.ino(),
        };
        // a failed mode drops `e`, which removes the own socket
        gut.then_some(e)
    }
}

impl Drop for Endpunkt {
    fn drop(&mut self) {
        if std::fs::symlink_metadata(&self.pfad)
            .is_ok_and(|m| m.dev() == self.geraet && m.ino() == self.inode)
        {
            let _ = std::fs::remove_file(&self.pfad);
        }
    }
}

/// Sets mode 0666 on the socket `pfad` with device `geraet` and inode `inode`, without following a link: macOS
/// `fchmodat` with `AT_SYMLINK_NOFOLLOW`, with the path measured before (macOS has no handle for a socket path; between
/// the measuring and `fchmodat` only a second writer in the folder could swap it, and the folder belongs to the service
/// account). Linux has no such flag: the socket is opened with `O_PATH | O_NOFOLLOW`, measured at the handle and changed
/// through `/proc/self/fd`, which names exactly that inode. Afterwards the path must still be that socket, with mode
/// 0666. Every decision lies outside the blocks of one system, so that a mutant of it is built on every system.
///
/// # Errors
/// A link or another object at the path, another device or inode, or any error of the system.
pub fn socket_modus(pfad: &Path, geraet: u64, inode: u64) -> io::Result<()> {
    use rustix::fs::{AtFlags, CWD, Mode};
    let modus = Mode::from_raw_mode(0o666);
    let am_pfad = |m: &std::fs::Metadata| {
        derselbe_socket(m.file_type().is_socket(), m.dev(), m.ino(), geraet, inode)
    };
    #[cfg(target_os = "macos")]
    let vorher = am_pfad(&std::fs::symlink_metadata(pfad)?);
    #[cfg(target_os = "linux")]
    let (vorher, griff) = {
        use rustix::fs::{FileType, OFlags};
        let griff = rustix::fs::open(
            pfad,
            OFlags::PATH.union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC),
            Mode::empty(),
        )?;
        let st = rustix::fs::fstat(&griff)?;
        let socket = FileType::from_raw_mode(st.st_mode) == FileType::Socket;
        (
            derselbe_socket(socket, st.st_dev, st.st_ino, geraet, inode),
            griff,
        )
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let vorher = {
        let _ = (CWD, AtFlags::empty(), modus);
        false
    };
    if !vorher {
        return Err(ErrorKind::InvalidInput.into());
    }
    #[cfg(target_os = "macos")]
    rustix::fs::chmodat(CWD, pfad, modus, AtFlags::SYMLINK_NOFOLLOW)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        let am_griff = format!("/proc/self/fd/{}", griff.as_raw_fd());
        rustix::fs::chmodat(CWD, am_griff.as_str(), modus, AtFlags::empty())?;
    }
    let m = std::fs::symlink_metadata(pfad)?;
    if !am_pfad(&m) {
        return Err(ErrorKind::InvalidInput.into());
    }
    if m.mode() & 0o777 != 0o666 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// A measured object is the bound socket: a socket with device `geraet` and inode `inode`.
fn derselbe_socket(socket: bool, dev: u64, ino: u64, geraet: u64, inode: u64) -> bool {
    socket && dev == geraet && ino == inode
}

/// One read line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gelesen {
    /// A line without its LF.
    Zeile(Vec<u8>),
    /// More than [`ZEILE_GRENZE`] bytes without LF: the first `ZEILE_GRENZE + 1` bytes. The connection cannot go on.
    ZuGross(Vec<u8>),
    /// The end of the connection, the end of the time or an error, before a whole line.
    Ende,
}

/// Reads lines of a connection; bytes after a LF stay for the next line.
#[derive(Debug, Default)]
pub struct Leser {
    rest: Vec<u8>,
}

impl Leser {
    /// The next line within `frist`, read through [`frist::Strom`] (EINTR does not end the wait early).
    pub fn zeile(&mut self, strom: &UnixStream, frist: Duration) -> Gelesen {
        let mut s = frist::Strom::mit_frist(strom, frist);
        loop {
            if let Some(i) = self.rest.iter().position(|b| *b == b'\n') {
                let zeile: Vec<u8> = self.rest.drain(..=i).collect();
                let zeile = zeile[..i].to_vec();
                if zeile.len() > ZEILE_GRENZE {
                    return Gelesen::ZuGross(zeile[..=ZEILE_GRENZE].to_vec());
                }
                return Gelesen::Zeile(zeile);
            }
            if self.rest.len() > ZEILE_GRENZE {
                return Gelesen::ZuGross(self.rest[..=ZEILE_GRENZE].to_vec());
            }
            let mut puffer = [0u8; 8192];
            match s.read(&mut puffer) {
                Ok(0) | Err(_) => return Gelesen::Ende,
                Ok(n) => self.rest.extend_from_slice(&puffer[..n]),
            }
        }
    }
}

/// Writes `zeile` and a LF within `frist`.
///
/// # Errors
/// Any error of writing, or the end of the time.
pub fn schreiben(strom: &UnixStream, zeile: &[u8], frist: Duration) -> io::Result<()> {
    let mut s = frist::Strom::mit_frist(strom, frist);
    let mut ganz = Vec::with_capacity(zeile.len() + 1);
    ganz.extend_from_slice(zeile);
    ganz.push(b'\n');
    s.write_all(&ganz)
}

/// The client side: the connection and the measured uid of the server, before any byte is written. `None` if the
/// endpoint is missing or refuses; the uid is `None` if the kernel does not give it.
#[must_use]
pub fn verbinden(pfad: &Path) -> Option<(UnixStream, Option<u32>)> {
    let strom = UnixStream::connect(pfad).ok()?;
    let uid = peer_uid(&strom);
    Some((strom, uid))
}
