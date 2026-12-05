//! The data files of the installation ([`crate::Daten`]): right before each call of `bwrap` the starter reads every
//! source and hands its content over on a descriptor, which `--perms 0644 --ro-bind-data <fd> <place>` reads.
//!
//! Why a descriptor and not `--ro-bind <file>`: a file of the host root appears inside as uid 65534, and copilot skips
//! a policy file that does not belong to uid 0 inside (measured with copilot 1.0.116). `bwrap` writes the content into
//! a new file inside, owned by the user of the enclosure (uid 0 in the profile of copilot), with mode 0644, and binds
//! it read-only.
//!
//! Each content stands in a `memfd` at offset 0 (a pipe could hold less than
//! [`DATEN_MAX`](crate::beschreibung::DATEN_MAX) bytes and would block the write). The descriptor of the `n`-th file is [`DATEN_FD`]` + n`, without close-on-exec; every other descriptor of
//! this module carries close-on-exec. A number that is taken already ends the start (fail closed), never another
//! number. `bwrap` reads each descriptor to its end once, so a test run and the start each lay their own
//! ([`Profil::daten_legen`]).

use std::path::Path;

use crate::beschreibung::{DATEN_FD, Daten};
use crate::fehler::Fehler;
use crate::profil::Profil;

/// The descriptors of the data files of one call of `bwrap`. They stay open as long as this value lives; the caller
/// keeps it until `bwrap` runs (`exec` or `spawn`) and drops it afterwards.
#[derive(Debug)]
pub struct DatenGelegt(Vec<std::fs::File>);

/// The source of a data file by its metadata: a regular file, owned by root or `uid`, writable for no group and no
/// other user. A link never gets here (the file is opened without following one). The size is judged by the read
/// itself: at most [`DATEN_MAX`](crate::beschreibung::DATEN_MAX) bytes. Only the Linux reader and the tests use it.
#[must_use]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn quelle_gut(datei: bool, besitzer: u32, modus: u32, uid: u32) -> bool {
    datei && (besitzer == 0 || besitzer == uid) && modus & 0o022 == 0
}

impl Profil {
    /// Lays the descriptors of the data files of the description for one call of `bwrap`: reads each source (no link,
    /// see [`quelle_gut`]) and puts its content on [`DATEN_FD`]` + n` without close-on-exec. Without data files it lays
    /// nothing.
    ///
    /// # Errors
    /// [`Fehler::QuelleUnbrauchbar`] when a source is missing, a link, not a plain file of root or the user, writable
    /// for others or too large, or when a descriptor cannot be made or its number is taken;
    /// [`Fehler::NichtVerfuegbar`] with data files on every system but Linux.
    pub fn daten_legen(&self) -> Result<DatenGelegt, Fehler> {
        daten_legen(&self.beschreibung.daten, self.beschreibung.system.uid)
    }
}

/// See [`Profil::daten_legen`].
pub(crate) fn daten_legen(daten: &[Daten], uid: u32) -> Result<DatenGelegt, Fehler> {
    let mut gelegt = DatenGelegt(Vec::new());
    for (fd, d) in (DATEN_FD..).zip(daten) {
        gelegt.0.push(eins_legen(&d.quelle, uid, fd)?);
    }
    Ok(gelegt)
}

// One body with a `cfg` block per system: cargo-mutants reads the text and does not evaluate `cfg`.
fn eins_legen(quelle: &Path, uid: u32, fd: i32) -> Result<std::fs::File, Fehler> {
    #[cfg(target_os = "linux")]
    {
        linux::legen(quelle, uid, fd)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (quelle, uid, fd);
        Err(Fehler::NichtVerfuegbar)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::fd::AsRawFd;
    use std::path::Path;

    use rustix::fs::{Mode, OFlags};
    use rustix::io::FdFlags;

    use super::quelle_gut;
    use crate::beschreibung::DATEN_MAX;
    use crate::fehler::Fehler;

    const UNBRAUCHBAR: Fehler = Fehler::QuelleUnbrauchbar("data file");

    /// Reads the source without following a link, judged by the metadata of the open file.
    fn lesen(quelle: &Path, uid: u32) -> Result<Vec<u8>, Fehler> {
        let offen = rustix::fs::open(
            quelle,
            OFlags::NOFOLLOW.union(OFlags::CLOEXEC),
            Mode::empty(),
        )
        .map_err(|_| UNBRAUCHBAR)?;
        let st = rustix::fs::fstat(&offen).map_err(|_| UNBRAUCHBAR)?;
        let datei =
            rustix::fs::FileType::from_raw_mode(st.st_mode) == rustix::fs::FileType::RegularFile;
        if !quelle_gut(datei, st.st_uid, st.st_mode, uid) {
            return Err(UNBRAUCHBAR);
        }
        let mut inhalt = Vec::new();
        File::from(offen)
            .take(DATEN_MAX + 1)
            .read_to_end(&mut inhalt)
            .map_err(|_| UNBRAUCHBAR)?;
        // one byte more than the limit is read, so a larger file is seen (also one that grew after the check)
        if inhalt.len() as u64 > DATEN_MAX {
            return Err(UNBRAUCHBAR);
        }
        Ok(inhalt)
    }

    pub(super) fn legen(quelle: &Path, uid: u32, fd: i32) -> Result<File, Fehler> {
        let inhalt = lesen(quelle, uid)?;
        let mem = rustix::fs::memfd_create("werkbank-daten", rustix::fs::MemfdFlags::CLOEXEC)
            .map_err(|_| UNBRAUCHBAR)?;
        let mut datei = File::from(mem);
        datei.write_all(&inhalt).map_err(|_| UNBRAUCHBAR)?;
        datei.seek(SeekFrom::Start(0)).map_err(|_| UNBRAUCHBAR)?;
        // the memfd got `fd` itself when it was the lowest free number (the test build of "Lauf starten" frees its
        // reservations right before); otherwise the lowest free number from `fd` on, and only `fd` itself, never another
        let neu = if datei.as_raw_fd() == fd {
            std::os::fd::OwnedFd::from(datei)
        } else {
            let neu = rustix::io::fcntl_dupfd_cloexec(&datei, fd).map_err(|_| UNBRAUCHBAR)?;
            if neu.as_raw_fd() != fd {
                return Err(Fehler::QuelleUnbrauchbar("descriptor of a data file taken"));
            }
            neu
        };
        rustix::io::fcntl_setfd(&neu, FdFlags::empty()).map_err(|_| UNBRAUCHBAR)?;
        Ok(File::from(neu))
    }
}

#[cfg(test)]
mod tests;
