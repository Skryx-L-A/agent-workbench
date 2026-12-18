//! Checks of places shared by the commands: raised rights, the mark of an interrupted restore, the blocked places (section 9,
//! step 2), new files without following a link.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Code;
use crate::umgebung::Umgebung;

/// The name of the mark of a running replacement (section 10.4).
pub const MARKE: &str = "ersetzen.laeuft";

/// Raised rights, then no mark of an interrupted restore.
///
/// # Errors
/// `sich.nicht_erhoeht` or `sich.unterbrochen`.
pub fn vorab(env: &dyn Umgebung) -> Result<(), Code> {
    if !env.erhoeht() {
        return Err(Code::NichtErhoeht);
    }
    if fs::symlink_metadata(env.schluessel_ordner().join(MARKE)).is_ok() {
        return Err(Code::Unterbrochen);
    }
    Ok(())
}

/// Every blocked place: the folders of the rows, the key folder, the default check target (unless `ausnahme`) and the places
/// the system names.
fn sperren(env: &dyn Umgebung, mit_pruefziel: bool) -> Vec<PathBuf> {
    let mut s = env.gesperrt();
    s.push(env.schluessel_ordner());
    if mit_pruefziel {
        s.push(env.pruefziel_vorgabe());
    }
    for w in env.liste() {
        if w.person {
            for p in env.personen(&w) {
                s.extend(env.ort(&w, Some(&p)));
            }
        } else {
            s.extend(env.ort(&w, None));
        }
    }
    s
}

/// True when `pfad` is not absolute, or equals or lies in a blocked place, by its text and, when it exists, resolved.
/// `ausnahme` is a place that is not blocked for this call (the default check target for the restore).
#[must_use]
pub fn gesperrt(env: &dyn Umgebung, pfad: &Path, ausnahme: Option<&Path>) -> bool {
    if !pfad.is_absolute()
        || pfad
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return true;
    }
    let sperren = sperren(env, ausnahme.is_none());
    let aufgeloest = fs::canonicalize(pfad).ok();
    sperren.iter().any(|s| {
        if pfad.starts_with(s) {
            return true;
        }
        let Some(a) = &aufgeloest else { return false };
        let s_auf = fs::canonicalize(s).unwrap_or_else(|_| s.clone());
        a.starts_with(&s_auf) || a.starts_with(s)
    })
}

/// The target exists, is a folder, is no link and takes a new file.
///
/// # Errors
/// `sich.ziel_unbeschreibbar`.
pub fn ordner_beschreibbar(ziel: &Path) -> Result<(), Code> {
    let meta = fs::symlink_metadata(ziel).map_err(|_| Code::ZielUnbeschreibbar)?;
    if !meta.is_dir() || meta.permissions().readonly() {
        return Err(Code::ZielUnbeschreibbar);
    }
    Ok(())
}

/// A new work folder below the key folder (section 8: the copy of a database); the caller removes it.
///
/// # Errors
/// [`Code::Intern`].
pub fn arbeitsordner(env: &dyn Umgebung) -> Result<PathBuf, Code> {
    let mut z = [0u8; 8];
    env.zufall(&mut z)?;
    let pfad = env
        .schluessel_ordner()
        .join(format!(".arbeit-{}", crate::format::hex(&z)));
    fs::create_dir(&pfad).map_err(|_| Code::Intern)?;
    env.rechte_verwaltung(&pfad, true)?;
    Ok(pfad)
}

/// A new file: create only (`O_CREAT|O_EXCL`, which also refuses a link at the last part), mode 0600 under Unix.
///
/// # Errors
/// The error of the system.
pub fn neu_anlegen(pfad: &Path) -> std::io::Result<fs::File> {
    let mut o = fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(pfad)
}

/// `fsync` on a folder (Unix); elsewhere nothing.
pub fn ordner_sync(ordner: &Path) {
    #[cfg(unix)]
    if let Ok(f) = fs::File::open(ordner) {
        let _ = f.sync_all();
    }
    #[cfg(not(unix))]
    let _ = ordner;
}

/// Removes a file or a folder with everything below it; a missing path is fine.
pub fn entfernen(pfad: &Path) {
    match fs::symlink_metadata(pfad) {
        Ok(m) if m.is_dir() => {
            let _ = fs::remove_dir_all(pfad);
        }
        Ok(_) => {
            let _ = fs::remove_file(pfad);
        }
        Err(_) => {}
    }
}
