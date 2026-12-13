//! The folder of the state of the draft marking (`lauf.entwurf`; contract `dienst`, Nachtrag 08.12.2026, point 1a): per session
//! one file `<kennung>.json` while its child runs (`laeuft`) and while its working folder is open (`offen`). The folder belongs to
//! the account of the service and has the mode 0711: the hook of the gate, under the account of the agent, can only see whether
//! a file exists, never list the folder or read a file (contract `export-tor`, section 10.3).

use std::path::Path;

use serde_json::{Value, json};

/// The child of the session runs; nothing is marked yet.
pub(super) const LAEUFT: &str = "laeuft";
/// The working folder holds something that stayed without the marking: it waits for a human.
pub(super) const OFFEN: &str = "offen";

/// A state file as the service reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "only the file system part under Unix finds a file"
    )
)]
pub(super) enum Akte {
    /// There is no file (`ENOENT`).
    Fehlt,
    /// The bytes of the file.
    Da(Vec<u8>),
    /// The folder or the file cannot be used.
    Unlesbar,
}

/// The bytes of a state file: exactly `fassung`, `sitzung`, `zustand` and `gruende`.
pub(super) fn text(kennung: &str, zustand: &str, gruende: &[String]) -> Vec<u8> {
    json!({"fassung": 1, "sitzung": kennung, "zustand": zustand, "gruende": gruende})
        .to_string()
        .into_bytes()
}

/// The form of a state file of `kennung`: whether it says `laeuft`, and its reasons; `None` for any other form.
pub(super) fn form(roh: &[u8], kennung: &str) -> Option<(bool, Vec<String>)> {
    let wert: Value = serde_json::from_slice(roh).ok()?;
    let o = wert.as_object()?;
    let gruende = o
        .get("gruende")?
        .as_array()?
        .iter()
        .map(|g| g.as_str().map(str::to_owned))
        .collect::<Option<Vec<String>>>()?;
    let laeuft = match o.get("zustand")?.as_str()? {
        LAEUFT => true,
        OFFEN => false,
        _ => return None,
    };
    let gut = o.len() == 4
        && o.get("fassung") == Some(&json!(1))
        && o.get("sitzung").and_then(Value::as_str) == Some(kennung);
    gut.then_some((laeuft, gruende))
}

#[cfg(unix)]
mod unix {
    //! The file system part under Unix: only descriptors relative to the checked folder.

    use std::ffi::CString;
    use std::io::{Read, Write};
    use std::os::fd::OwnedFd;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    use rustix::fs::{
        AtFlags, CWD, Dir, FileType, Mode, OFlags, fstat, fsync, openat, renameat, unlinkat,
    };
    use rustix::io::Errno;

    use super::Akte;
    use crate::loeschen::sitzungsname_gut;

    const ORDNER_OFFEN: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    const DATEI_OFFEN: OFlags = OFlags::RDONLY
        .union(OFlags::NOFOLLOW)
        .union(OFlags::NONBLOCK)
        .union(OFlags::CLOEXEC);
    const NEU_OFFEN: OFlags = OFlags::WRONLY
        .union(OFlags::CREATE)
        .union(OFlags::EXCL)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    /// The largest state file that is read.
    const MAX: u64 = 65_536;

    /// The counter of the side files of this process.
    static ZAEHLER: AtomicU64 = AtomicU64::new(0);

    /// The folder, when it is a folder of the account of the service with exactly the mode 0711.
    pub(super) fn ordner(pfad: &Path) -> Option<OwnedFd> {
        let dir = openat(CWD, pfad, ORDNER_OFFEN, Mode::empty()).ok()?;
        let st = fstat(&dir).ok()?;
        let gut =
            st.st_uid == rustix::process::geteuid().as_raw() && (st.st_mode & 0o7777) == 0o711;
        gut.then_some(dir)
    }

    /// The name of the file of `kennung`; only an identifier `s-<n>` of the service has one.
    fn name(kennung: &str) -> Option<CString> {
        if !sitzungsname_gut(kennung) {
            return None;
        }
        CString::new(format!("{kennung}.json")).ok()
    }

    /// Writes the file of `kennung` through a side file made exclusively with the mode 0600, `fsync` and `renameat`.
    pub(super) fn schreiben(pfad: &Path, kennung: &str, roh: &[u8]) -> bool {
        let (Some(dir), Some(name)) = (ordner(pfad), name(kennung)) else {
            return false;
        };
        let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let Ok(seite) = CString::new(format!(".wb-entwurf-{}-{n}", std::process::id())) else {
            return false;
        };
        let Ok(fd) = openat(&dir, &seite, NEU_OFFEN, Mode::RUSR | Mode::WUSR) else {
            return false;
        };
        let mut datei = std::fs::File::from(fd);
        let ersetzt = datei
            .write_all(roh)
            .ok()
            .and_then(|()| fsync(&datei).ok())
            .and_then(|()| renameat(&dir, &seite, &dir, &name).ok());
        if ersetzt.is_none() {
            let _ = unlinkat(&dir, &seite, AtFlags::empty());
            return false;
        }
        let _ = fsync(&dir);
        true
    }

    /// The bytes of the file of `kennung`, at most [`MAX`].
    pub(super) fn lesen(pfad: &Path, kennung: &str) -> Akte {
        let (Some(dir), Some(name)) = (ordner(pfad), name(kennung)) else {
            return Akte::Unlesbar;
        };
        let fd = match openat(&dir, &name, DATEI_OFFEN, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => return Akte::Fehlt,
            Err(_) => return Akte::Unlesbar,
        };
        if !fstat(&fd).is_ok_and(|st| FileType::from_raw_mode(st.st_mode) == FileType::RegularFile)
        {
            return Akte::Unlesbar;
        }
        let mut roh = Vec::new();
        match std::fs::File::from(fd).take(MAX).read_to_end(&mut roh) {
            Ok(_) => Akte::Da(roh),
            Err(_) => Akte::Unlesbar,
        }
    }

    /// Removes the file of `kennung`; a missing file is no failure.
    pub(super) fn loeschen(pfad: &Path, kennung: &str) -> bool {
        let (Some(dir), Some(name)) = (ordner(pfad), name(kennung)) else {
            return false;
        };
        matches!(
            unlinkat(&dir, &name, AtFlags::empty()),
            Ok(()) | Err(Errno::NOENT)
        )
    }

    /// The identifiers of every file `s-<n>.json` of the folder, sorted; `None` when the folder cannot be used.
    pub(super) fn kennungen(pfad: &Path) -> Option<Vec<String>> {
        let dir = ordner(pfad)?;
        let mut kennungen = Vec::new();
        for e in Dir::read_from(&dir).ok()? {
            let e = e.ok()?;
            let name = e
                .file_name()
                .to_str()
                .ok()
                .and_then(|n| n.strip_suffix(".json"));
            if let Some(k) = name.filter(|k| sitzungsname_gut(k)) {
                kennungen.push(k.to_owned());
            }
        }
        kennungen.sort();
        Some(kennungen)
    }
}

// Under other systems than Unix the folder cannot be checked for its owner and mode: every step fails, and a session with the
// marking does not start there (contract `dienst`, Nachtrag 08.12.2026, point 7). The branch stands in the same function, as in
// `entwurf.rs`.

/// Writes the file of `kennung` (see `unix::schreiben`); `false` on any failure.
pub(super) fn schreiben(ordner: &Path, kennung: &str, roh: &[u8]) -> bool {
    #[cfg(unix)]
    {
        unix::schreiben(ordner, kennung, roh)
    }
    #[cfg(not(unix))]
    {
        let _ = (ordner, kennung, roh);
        false
    }
}

/// Reads the file of `kennung` (see `unix::lesen`).
pub(super) fn lesen(ordner: &Path, kennung: &str) -> Akte {
    #[cfg(unix)]
    {
        unix::lesen(ordner, kennung)
    }
    #[cfg(not(unix))]
    {
        let _ = (ordner, kennung);
        Akte::Unlesbar
    }
}

/// Removes the file of `kennung` (see `unix::loeschen`); `false` on any failure.
pub(super) fn loeschen(ordner: &Path, kennung: &str) -> bool {
    #[cfg(unix)]
    {
        unix::loeschen(ordner, kennung)
    }
    #[cfg(not(unix))]
    {
        let _ = (ordner, kennung);
        false
    }
}

/// The identifiers of the files of the folder (see `unix::kennungen`).
pub(super) fn kennungen(ordner: &Path) -> Option<Vec<String>> {
    #[cfg(unix)]
    {
        unix::kennungen(ordner)
    }
    #[cfg(not(unix))]
    {
        let _ = ordner;
        None
    }
}
