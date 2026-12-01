//! The folder mark under Windows (contract 1, E6, "Ordnermarke"; decision of the orchestrator, 01.12.2026, F2): the same file
//! `ordnermarken.json` and lock `ordnermarken.lock` in the state folder of the person, the same decision
//! ([`crate::marke_regel`]) in the Windows spelling, the same codes as under Unix.
//!
//! What differs from [`crate::marke`] is the way to the files. The lock is `std::fs::File::try_lock` (under Windows
//! `LockFileEx`, exclusive) instead of `flock`; the list is replaced by `std::fs::rename` (under Windows `MoveFileExW` with
//! `MOVEFILE_REPLACE_EXISTING`) instead of `renameat`. The folder and the files are opened through an [`Ablage`]: under
//! Windows `sys::windows` opens the state folder with `winsys::eigen_oeffnen` and holds it, so it cannot be renamed while the
//! mark is written, and opens and makes the files as own files of the person (`winsys::eigen_oeffnen`,
//! `winsys::eigen_anlegen`). The order runs here, on every system, so that the order, the codes and the lost races are
//! tested on every machine with real files.
//!
//! As under Unix the lock is held only to read, decide and rename; the new file is written and flushed between two holds.
//! There is no flush of the folder after the rename: `std` has none for a folder under Windows, and NTFS logs the change of
//! the folder in its journal (derived).

use std::fs::File;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::fehler::Fehler;
use crate::marke_regel::{
    Anfrage, MARKEN_MAX, Marke, Schreibung, entscheiden_mit, lesen_marken_mit, schreiben_marken,
};
pub use crate::marke_regel::{MARKEN_DATEI, SPERR_DATEI, SPERR_FRIST};

/// The state folder of the marks, held open. Every error is a fault of the folder or of a file
/// (`lauf.ordner_marke_kaputt`), except where a method names another answer.
pub trait Ablage {
    /// Opens the lock file [`SPERR_DATEI`] in the folder, and makes it when it is missing. The handle can be locked.
    ///
    /// # Errors
    /// The file is no own file or cannot be opened or made.
    fn sperrdatei(&self) -> std::io::Result<File>;

    /// Opens the list [`MARKEN_DATEI`] in the folder to read it; `None` when it is missing.
    ///
    /// # Errors
    /// The file is no own file or cannot be opened.
    fn liste(&self) -> std::io::Result<Option<File>>;

    /// Makes the new file `name` in the folder, never over an existing entry; `None` when the name is taken.
    ///
    /// # Errors
    /// The file cannot be made.
    fn anlegen(&self, name: &str) -> std::io::Result<Option<File>>;

    /// Renames the new file `name` over the list.
    ///
    /// # Errors
    /// The rename fails; the old list stands.
    fn umbenennen(&self, name: &str) -> std::io::Result<()>;

    /// Removes the own new file `name`, best effort.
    fn weg(&self, name: &str);
}

fn kaputt<T>(_: T) -> Fehler {
    Fehler::OrdnerMarkeKaputt
}

/// Takes the exclusive lock, waiting at most `frist`; the held file is the lock and gives it back when it is dropped.
fn sperren<A: Ablage>(ablage: &A, frist: Duration) -> Result<File, Fehler> {
    let ende = Instant::now() + frist;
    let sperre = ablage.sperrdatei().map_err(kaputt)?;
    loop {
        match sperre.try_lock() {
            Ok(()) => return Ok(sperre),
            // the rest of the time, not a comparison of two instants (as under Unix)
            Err(std::fs::TryLockError::WouldBlock)
                if !ende.saturating_duration_since(Instant::now()).is_zero() =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return Err(Fehler::OrdnerMarkeKaputt),
        }
    }
}

/// The bytes of the list, `None` when it is missing; every other fault is broken. At most one byte more than the largest
/// list is read, so a longer file is broken.
fn bytes<A: Ablage>(ablage: &A) -> Result<Option<Vec<u8>>, Fehler> {
    let Some(datei) = ablage.liste().map_err(kaputt)? else {
        return Ok(None);
    };
    let mut text = Vec::new();
    datei
        .take(MARKEN_MAX + 1)
        .read_to_end(&mut text)
        .map_err(kaputt)?;
    Ok(Some(text))
}

/// The marks of the bytes of the list in the Windows spelling; `None` (no file) is the empty list.
fn marken_aus(bytes: Option<&[u8]>, klassen: &[String]) -> Result<Vec<Marke>, Fehler> {
    bytes.map_or_else(
        || Ok(Vec::new()),
        |b| lesen_marken_mit(b, klassen, Schreibung::Windows),
    )
}

/// Counter of the new files of this process: with the process id it makes the name of a new file unique.
static NEU_ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// How often a new name is drawn when the name is taken.
const NAMEN_MAX: usize = 16;

/// Makes the new file of the list beside the old one, writes and flushes it, and returns its name. A taken name is never
/// removed: the next one is drawn. On a fault the new file is removed.
fn neue_datei<A: Ablage>(ablage: &A, marken: &[Marke]) -> Result<String, Fehler> {
    let (neu, mut datei) = (0..NAMEN_MAX)
        .find_map(|_| {
            let n = NEU_ZAEHLER.fetch_add(1, Ordering::Relaxed);
            let neu = format!("{MARKEN_DATEI}.{}.{n}.neu", std::process::id());
            match ablage.anlegen(&neu) {
                Ok(None) => None,
                Ok(Some(d)) => Some(Ok((neu, d))),
                Err(e) => Some(Err(e)),
            }
        })
        .ok_or(Fehler::OrdnerMarkeKaputt)?
        .map_err(kaputt)?;
    let geschrieben = datei
        .write_all(schreiben_marken(marken).as_bytes())
        .and_then(|()| datei.sync_all());
    // the handle shares no deletion under Windows: it is closed before the rename
    drop(datei);
    if geschrieben.is_err() {
        ablage.weg(&neu);
        return Err(Fehler::OrdnerMarkeKaputt);
    }
    Ok(neu)
}

/// Renames the new file over the list; on a fault the new file is removed and the old list stands.
fn umbenennen<A: Ablage>(ablage: &A, neu: &str) -> Result<(), Fehler> {
    ablage.umbenennen(neu).map_err(|_| {
        ablage.weg(neu);
        Fehler::OrdnerMarkeKaputt
    })
}

/// Step 5b under Windows: checks the marks for the request and writes the mark of the folder, in the order of
/// [`crate::marke::pruefen_und_markieren`]. Under the first hold the list is read and the decision runs on it; the new file is
/// written and flushed without the lock; under the second hold it is renamed over the list only if the list is still byte for
/// byte the one the decision read. Did another start change it in between, the new file is removed and the decision runs
/// again on the new list, this time with the write under the lock, so the second round always ends.
///
/// `anfrage.ordner` is the final path of the open working folder without `\\?\`; `zufall` gives a new key.
///
/// # Errors
/// `lauf.ordner_marke_kaputt` (78; also a held lock after `frist`, a broken file, a file of another owner), `lauf.ordner_marke_kennung`
/// (78), `lauf.ordner_anderer_kunde` (77) or `lauf.ordner_hoeher_markiert` (77); `lauf.intern` when `zufall` gives no key.
pub fn pruefen_und_markieren<A: Ablage>(
    ablage: &A,
    anfrage: Anfrage<'_>,
    klassen: &[String],
    frist: Duration,
    zufall: &mut dyn FnMut() -> Option<String>,
) -> Result<(), Fehler> {
    let (gelesen, neu) = {
        let _sperre = sperren(ablage, frist)?;
        let gelesen = bytes(ablage)?;
        let marken = marken_aus(gelesen.as_deref(), klassen)?;
        match entscheiden_mit(marken, anfrage, klassen, zufall, Schreibung::Windows)? {
            None => return Ok(()),
            Some(neu) => (gelesen, neu),
        }
    };
    let name = neue_datei(ablage, &neu)?;
    let zweite = sperren(ablage, frist).and_then(|s| bytes(ablage).map(|j| (s, j)));
    let (sperre, jetzt) = match zweite {
        Ok(z) => z,
        Err(f) => {
            ablage.weg(&name);
            return Err(f);
        }
    };
    if jetzt != gelesen {
        // another start changed the list in between: decide again on it, all under the lock
        ablage.weg(&name);
        let marken = marken_aus(jetzt.as_deref(), klassen)?;
        return match entscheiden_mit(marken, anfrage, klassen, zufall, Schreibung::Windows)? {
            None => Ok(()),
            Some(neu) => umbenennen(ablage, &neue_datei(ablage, &neu)?),
        };
    }
    umbenennen(ablage, &name)?;
    drop(sperre);
    Ok(())
}

#[cfg(test)]
mod tests;
