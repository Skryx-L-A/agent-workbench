//! Step 6b under Windows, the lock of the data folders (contract windows-einschluss, addendum 01.12.2026 "Sperre der Datenordner
//! der Werkbank"): a working folder whose final path is equal to a data folder of the workbench, below it or above it is refused.
//! The data folders are `<LocalAppData>\agent-workbench` and `<ProgramData>\agent-workbench` (decisions of the orchestrator,
//! 01.12.2026; "above" because `FILE_DELETE_CHILD` on the parent folder allows renaming `agent-workbench`).
//!
//! The comparison ([`lage`], [`pruefen`]) is pure and runs on every system; the case rule comes from the caller as `gleich`
//! (under Windows `CompareStringOrdinal` with `bIgnoreCase` TRUE). The system part ([`datenordner`]) stands behind
//! `cfg(windows)`: the roots come from `winsys` (`SHGetKnownFolderPath`, never from the environment), and their final paths from
//! the open handle.

use crate::fehler::Fehler;

/// The name of the data folder below each root.
pub const NAME: &str = "agent-workbench";

/// The reason of a refusal by the lock (contract windows-einschluss, stage 11 "Sperrliste").
pub const GRUND: &str = "einschluss.pfad_geschuetzt";

/// Where the working folder stands to a data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    /// The working folder is the data folder.
    Gleich,
    /// The working folder lies below the data folder.
    Darunter,
    /// The working folder lies above the data folder (a parent of it).
    Darueber,
}

/// A fault of step 6b by this lock. Both end the start with exit 69 and `lauf.einschluss_fehlt` ([`DatenordnerFehler::fehler`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatenordnerFehler {
    /// The working folder is equal to a data folder, below or above it ([`GRUND`]).
    Geschuetzt(Lage),
    /// A root could not be named or opened, or its final path has no drive form (fail closed).
    Wurzel,
}

impl DatenordnerFehler {
    /// The fault of the program: always `lauf.einschluss_fehlt`, exit 69.
    #[must_use]
    pub const fn fehler(self) -> Fehler {
        Fehler::EinschlussFehlt
    }

    /// The reason inside the enclosure check: [`GRUND`] for a refusal; `None` for a root that failed.
    #[must_use]
    pub const fn grund(self) -> Option<&'static str> {
        match self {
            Self::Geschuetzt(_) => Some(GRUND),
            Self::Wurzel => None,
        }
    }
}

/// The data folder below the final path `wurzel` of a root: `wurzel` and `\agent-workbench` (a drive root keeps its one `\`).
#[must_use]
pub fn datenordner_von(wurzel: &str) -> String {
    format!("{}\\{NAME}", ohne_schraegstrich(wurzel))
}

/// Where the final path `arbeitsordner` stands to the data folder `daten`, or `None` when it is neither equal nor below nor above.
///
/// Equal: `gleich` says so for the whole paths. Below: the first characters of `arbeitsordner` in the length of `daten` (in UTF-16
/// units, as `CompareStringOrdinal` counts) are equal by `gleich`, and the next character is `\`. Above: the same the other way
/// round. A `\` at the end of either path is left out first, so a drive root `C:\` is above `C:\agent-workbench`. A sibling such
/// as `agent-workbench2` is none of the three.
#[must_use]
pub fn lage(arbeitsordner: &str, daten: &str, gleich: impl Fn(&str, &str) -> bool) -> Option<Lage> {
    let a = ohne_schraegstrich(arbeitsordner);
    let d = ohne_schraegstrich(daten);
    if gleich(a, d) {
        Some(Lage::Gleich)
    } else if beginnt_mit(a, d, &gleich) {
        Some(Lage::Darunter)
    } else if beginnt_mit(d, a, &gleich) {
        Some(Lage::Darueber)
    } else {
        None
    }
}

/// The check of step 6b against all data folders `daten`.
///
/// # Errors
/// [`DatenordnerFehler::Geschuetzt`] with the first [`Lage`] found.
pub fn pruefen<S: AsRef<str>>(
    arbeitsordner: &str,
    daten: &[S],
    gleich: impl Fn(&str, &str) -> bool,
) -> Result<(), DatenordnerFehler> {
    for d in daten {
        if let Some(l) = lage(arbeitsordner, d.as_ref(), &gleich) {
            return Err(DatenordnerFehler::Geschuetzt(l));
        }
    }
    Ok(())
}

/// The path without the `\` characters at its end.
fn ohne_schraegstrich(pfad: &str) -> &str {
    pfad.trim_end_matches('\\')
}

/// Whether `text` begins with `vorsatz` by `gleich` (in the UTF-16 length of `vorsatz`) and the next character is `\`.
fn beginnt_mit(text: &str, vorsatz: &str, gleich: &impl Fn(&str, &str) -> bool) -> bool {
    let n = vorsatz.encode_utf16().count();
    let mut einheiten = 0_usize;
    for (i, c) in text.char_indices() {
        if einheiten == n {
            return c == '\\' && gleich(&text[..i], vorsatz);
        }
        if einheiten > n {
            return false;
        }
        einheiten += c.len_utf16();
    }
    false
}

/// The final path of a handle without the prefix `\\?\`, when the rest has the form of a Windows path or is a drive root.
#[must_use]
pub fn endpfad(endgueltig: &str) -> Option<&str> {
    endgueltig
        .strip_prefix(r"\\?\")
        .filter(|ohne| laufwerkspfad(ohne))
}

/// A drive letter, `:` and `\` at the start, nothing of a UNC or device path. The full rule of a Windows path is not needed here:
/// the text is the final path the system gave, and it is only compared.
fn laufwerkspfad(pfad: &str) -> bool {
    let b = pfad.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// The two data folders of this machine and person (system part): `FOLDERID_LocalAppData` of the user of this process and
/// `FOLDERID_ProgramData` by `winsys`, each opened (links followed) and taken by its final path, with `\agent-workbench`. The data
/// folders themselves need not exist.
///
/// # Errors
/// [`DatenordnerFehler::Wurzel`] when a known folder cannot be named, a root cannot be opened or its final path has no drive form.
#[cfg(windows)]
pub fn datenordner() -> Result<[String; 2], DatenordnerFehler> {
    let lokal = winsys::lokale_appdaten().map_err(|_| DatenordnerFehler::Wurzel)?;
    let programm = winsys::programmdaten().map_err(|_| DatenordnerFehler::Wurzel)?;
    Ok([
        datenordner_von(&wurzel_endpfad(&lokal)?),
        datenordner_von(&wurzel_endpfad(&programm)?),
    ])
}

/// The final path of the root `pfad`: opened as a folder with attributes only (`FILE_FLAG_BACKUP_SEMANTICS`, sharing all), then
/// `GetFinalPathNameByHandleW` by `winsys::kanonisch`.
#[cfg(windows)]
fn wurzel_endpfad(pfad: &std::path::Path) -> Result<String, DatenordnerFehler> {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_READ_ATTRIBUTES | SYNCHRONIZE; FILE_FLAG_BACKUP_SEMANTICS opens a folder; FILE_SHARE_READ | WRITE | DELETE
    const ZUGRIFF: u32 = 0x0080 | 0x0010_0000;
    const ORDNER: u32 = 0x0200_0000;
    const TEILEN: u32 = 0x1 | 0x2 | 0x4;
    let griff = std::fs::OpenOptions::new()
        .access_mode(ZUGRIFF)
        .share_mode(TEILEN)
        .custom_flags(ORDNER)
        .open(pfad)
        .map_err(|_| DatenordnerFehler::Wurzel)?;
    if !griff
        .metadata()
        .map_err(|_| DatenordnerFehler::Wurzel)?
        .is_dir()
    {
        return Err(DatenordnerFehler::Wurzel);
    }
    let endgueltig = winsys::kanonisch(&griff).map_err(|_| DatenordnerFehler::Wurzel)?;
    endpfad(&endgueltig)
        .map(str::to_owned)
        .ok_or(DatenordnerFehler::Wurzel)
}

#[cfg(test)]
mod tests;
