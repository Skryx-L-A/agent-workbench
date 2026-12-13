//! The minimum version of the Node of pi (contract 1, "Mindestfassung der Node von pi"; contract `paket`, "Mindestfassung von
//! Node", OPEN 58 and limit PG-3). Under Linux the package ships no Node: pi runs on the Node of the company. The package
//! names the minimum version of each line in one file ([`LISTE`]); `postinst` warns at the installation, and the start of pi
//! warns at every start, with the same file in the same form and the same wording. The check never stops a start: it gives at
//! most one line, which step 8 writes on standard error (fail open, like the hint of the platform).
//!
//! The decision is pure and on every system ([`liste_lesen`], [`kopf_fassung`], [`ordner_fassung`], [`dpkg_fassung`],
//! [`zeile`]); only the reading of the files ([`hinweis`]) is Unix. The program never runs a Node to ask for its version: the
//! version comes from files, in the order of `postinst`.

use std::collections::BTreeMap;

/// The file of the minimum versions in the package (contract `paket`, "Mindestfassung von Node"): one line
/// `<linie> <linie>.<minor>.<patch>` per line of Node. The test build reads `node-mindest.txt` in the folder of the program.
pub const LISTE: &str = "/usr/share/werkbank/node-mindest.txt";

/// The status file of dpkg: the third source of the version, only for `/usr/bin/node` (the package `nodejs`).
pub const DPKG_STATUS: &str = "/var/lib/dpkg/status";

/// The Node of the package `nodejs`; only for it the third source counts.
pub const APT_NODE: &str = "/usr/bin/node";

/// The largest list and the largest header file that are read (the limit of `postinst` for the header, `NM_GROESSE`).
pub const DATEI_MAX: u64 = 65536;

/// The largest status file of dpkg that the program reads ([`Orte::status_max`]); a larger one gives no version.
pub const STATUS_MAX: u64 = 64 * 1024 * 1024;

/// The line when the list is there but broken: the same text as in `postinst`.
pub const NICHT_LESBAR: &str =
    "werkbank: Warnung: Mindestfassungen von Node nicht lesbar, Node von pi nicht geprueft";

/// A version `<a>.<b>.<c>`.
pub type Fassung = (u32, u32, u32);

/// The list of the minimum versions: for each line its minimum `(minor, patch)`.
pub type Liste = BTreeMap<u32, (u32, u32)>;

/// One number of the form: digits only, no leading zero, at most four digits (`NM_ZAHL` of `postinst`).
fn zahl(t: &str) -> Option<u32> {
    let form = !t.is_empty()
        && t.len() <= 4
        && t.bytes().all(|b| b.is_ascii_digit())
        && (t == "0" || !t.starts_with('0'));
    if !form {
        return None;
    }
    t.parse().ok()
}

/// `<a>.<b>.<c>` with three numbers of the form, else `None`.
#[must_use]
pub fn fassung_form(t: &str) -> Option<Fassung> {
    let mut teile = t.split('.');
    let f = (
        zahl(teile.next()?)?,
        zahl(teile.next()?)?,
        zahl(teile.next()?)?,
    );
    teile.next().is_none().then_some(f)
}

/// The text of the list (contract `paket`, "Mindestfassung von Node"): one line `<linie> <mindestfassung>`, one space between;
/// lines with `#` in front and empty lines do not count. Every other line, a CR anywhere, a line whose number is not the major
/// version of its minimum version, or a line twice makes the whole file invalid (`None`); there is no list read in part. A
/// file without an entry is valid.
#[must_use]
pub fn liste_lesen(text: &[u8]) -> Option<Liste> {
    if text.contains(&b'\r') {
        return None;
    }
    let mut liste = Liste::new();
    for zeile in text.split(|b| *b == b'\n') {
        if zeile.is_empty() || zeile.starts_with(b"#") {
            continue;
        }
        let zeile = std::str::from_utf8(zeile).ok()?;
        let (linie, fassung) = zeile.split_once(' ')?;
        let linie = zahl(linie)?;
        let (a, b, c) = fassung_form(fassung)?;
        if a != linie || liste.insert(linie, (b, c)).is_some() {
            return None;
        }
    }
    Some(liste)
}

/// The value of the first line `#define NODE_<name> <ziffern>` of the header text, exactly so (`postinst`, `nm_kopf`).
fn kopf_wert<'a>(text: &'a [u8], name: &str) -> Option<&'a str> {
    let vorn = format!("#define NODE_{name} ");
    text.split(|b| *b == b'\n').find_map(|z| {
        let wert = z.strip_prefix(vorn.as_bytes())?;
        let wert = std::str::from_utf8(wert).ok()?;
        (!wert.is_empty() && wert.bytes().all(|b| b.is_ascii_digit())).then_some(wert)
    })
}

/// Source 1, the text of `<prefix>/include/node/node_version.h`: the version of the lines `NODE_MAJOR_VERSION`,
/// `NODE_MINOR_VERSION` and `NODE_PATCH_VERSION`, only with `NODE_VERSION_IS_RELEASE 1` (a pre-release does not count).
#[must_use]
pub fn kopf_fassung(text: &[u8]) -> Option<Fassung> {
    if kopf_wert(text, "VERSION_IS_RELEASE")? != "1" {
        return None;
    }
    fassung_form(&format!(
        "{}.{}.{}",
        kopf_wert(text, "MAJOR_VERSION")?,
        kopf_wert(text, "MINOR_VERSION")?,
        kopf_wert(text, "PATCH_VERSION")?
    ))
}

/// Source 2, the real path of the Node: the version folder of nvm (`.../versions/node/v<a>.<b>.<c>/bin/node`) or of mise
/// (`.../installs/node/<a>.<b>.<c>/bin/node`), the folder right above `bin`. `v27.0.0-rc.1` has no form and does not count.
#[must_use]
pub fn ordner_fassung(node: &str) -> Option<Fassung> {
    let (vor, name) = node.strip_suffix("/bin/node")?.rsplit_once('/')?;
    if vor.ends_with("/versions/node") {
        fassung_form(name.strip_prefix('v')?)
    } else if vor.ends_with("/installs/node") {
        fassung_form(name)
    } else {
        None
    }
}

/// Source 3, the status file of dpkg: the field `Version` of the first paragraph with `Package: nodejs` whose `Status` ends in
/// `installed`, without the epoch (up to the first `:`) and without the suffix from the first character that is neither digit
/// nor dot (`1:22.22.1+dfsg-1ubuntu2` gives `22.22.1`), as `postinst` cuts the output of `dpkg-query`.
#[must_use]
pub fn dpkg_fassung(status: &[u8]) -> Option<Fassung> {
    let text = String::from_utf8_lossy(status);
    let absatz = text.split("\n\n").find(|absatz| {
        let mut paket = false;
        let mut installiert = false;
        for z in absatz.lines() {
            paket |= z == "Package: nodejs";
            installiert |= z.starts_with("Status: ") && z.ends_with(" installed");
        }
        paket && installiert
    })?;
    let version = absatz.lines().find_map(|z| z.strip_prefix("Version: "))?;
    let ohne_epoche = version.split_once(':').map_or(version, |(_, r)| r);
    let ende = ohne_epoche
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(ohne_epoche.len());
    fassung_form(&ohne_epoche[..ende])
}

/// What the start knows about the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListenLage {
    /// The file is not there: no line (an installation without the file is broken; `postinst` warned at the installation).
    Fehlt,
    /// The file is there but cannot be read or has no valid form: the warning [`NICHT_LESBAR`].
    Kaputt,
    /// The valid list.
    Da(Liste),
}

/// The line of the start for a Node of pi with the version `fassung` (`None`: no source gave one). Only two lines, both
/// warnings with the wording of `postinst`: [`NICHT_LESBAR`] for a broken list, and the line under the minimum version. A
/// missing list, a version that was not found, a line without an entry and a version equal to or above the minimum give no
/// line: the start writes no line that is not a warning. Compared as numbers (`26.9.0` is below `26.15.0`).
#[must_use]
pub fn zeile(liste: &ListenLage, fassung: Option<Fassung>) -> Option<String> {
    let liste = match liste {
        ListenLage::Fehlt => return None,
        ListenLage::Kaputt => return Some(NICHT_LESBAR.to_owned()),
        ListenLage::Da(l) => l,
    };
    let (a, b, c) = fassung?;
    let &(mb, mc) = liste.get(&a)?;
    ((b, c) < (mb, mc)).then(|| {
        format!(
            "werkbank: Warnung: Node {a}.{b}.{c} von pi liegt unter der Mindestfassung {a}.{mb}.{mc} der Linie {a}; bitte Node aktualisieren"
        )
    })
}

/// The places the check reads. [`Orte::dieses_baus`] gives those of the program; the tests pass their own.
#[cfg(unix)]
#[derive(Debug, Clone)]
pub struct Orte {
    /// The list of the minimum versions.
    pub liste: std::path::PathBuf,
    /// The status file of dpkg.
    pub status: std::path::PathBuf,
    /// The Node for which the status file counts.
    pub apt_node: std::path::PathBuf,
    /// Where the check of the owners of the header ends (`/` in the program).
    pub wurzel: std::path::PathBuf,
    /// The owner the header and every folder above it must have (root in the program).
    pub eigner: u32,
    /// The largest status file of dpkg that is read ([`STATUS_MAX`] in the program); a larger one gives no version.
    pub status_max: u64,
}

#[cfg(unix)]
impl Orte {
    /// The places of this build: [`LISTE`], or in the test build (feature `pruefbau`) `node-mindest.txt` in the folder of
    /// the program, like `lauf.json`; [`DPKG_STATUS`], [`APT_NODE`], `/`, root and [`STATUS_MAX`].
    #[must_use]
    pub fn dieses_baus() -> Orte {
        let liste = if cfg!(feature = "pruefbau") {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.canonicalize().ok())
                .and_then(|p| p.parent().map(|o| o.join("node-mindest.txt")))
                .unwrap_or_default()
        } else {
            std::path::PathBuf::from(LISTE)
        };
        Orte {
            liste,
            status: std::path::PathBuf::from(DPKG_STATUS),
            apt_node: std::path::PathBuf::from(APT_NODE),
            wurzel: std::path::PathBuf::from("/"),
            eigner: 0,
            status_max: STATUS_MAX,
        }
    }
}

/// Why a file was not read.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lesefehler {
    Fehlt,
    Kaputt,
}

/// Reads a regular file of at most `max` bytes. The file is opened without blocking (a FIFO never holds the start) and
/// checked on the open descriptor.
#[cfg(unix)]
fn datei_lesen(pfad: &std::path::Path, max: u64) -> Result<Vec<u8>, Lesefehler> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let datei = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits().cast_signed())
        .open(pfad)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Lesefehler::Fehlt
            } else {
                Lesefehler::Kaputt
            }
        })?;
    let meta = datei.metadata().map_err(|_| Lesefehler::Kaputt)?;
    if !meta.is_file() || meta.len() > max {
        return Err(Lesefehler::Kaputt);
    }
    // never more than the limit, even when the file grows after the check
    let mut text = Vec::new();
    datei
        .take(max)
        .read_to_end(&mut text)
        .map_err(|_| Lesefehler::Kaputt)?;
    Ok(text)
}

/// The Node that pi runs with: the first `node` along `path` (the `PATH` of the harness from `lauf.json`) that is a file and
/// executable, as `env node` of the first line of pi finds it, with its real path. Entries that are not absolute are
/// skipped. `None` without one.
#[cfg(unix)]
#[must_use]
pub fn node_finden(path: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    path.split(':')
        .filter(|d| d.starts_with('/'))
        .map(|d| std::path::Path::new(d).join("node"))
        .find(|k| {
            std::fs::metadata(k).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
        .and_then(|k| std::fs::canonicalize(k).ok())
}

/// `pfad` and every folder above it up to `orte.wurzel` are no link, belong to `orte.eigner` and may not be written by group or
/// others (`postinst`: `readlink -f` equal to the path, and `nm_sicher`). Then no other user can swap the file between the
/// check and the reading.
#[cfg(unix)]
fn sicher(pfad: &std::path::Path, orte: &Orte) -> bool {
    use std::os::unix::fs::MetadataExt;
    for p in pfad.ancestors() {
        let Ok(m) = std::fs::symlink_metadata(p) else {
            return false;
        };
        if m.file_type().is_symlink() {
            return false;
        }
        if m.uid() != orte.eigner || m.mode() & 0o022 != 0 {
            return false;
        }
        if p == orte.wurzel {
            return true;
        }
    }
    false
}

/// Source 1 for the real path `node`: the header of the prefix (the folder above `bin`), only when it and every folder above it
/// are safe ([`sicher`]: no link on any level) and it is a regular file of at most [`DATEI_MAX`] bytes ([`datei_lesen`]).
#[cfg(unix)]
fn kopf_lesen(node: &std::path::Path, orte: &Orte) -> Option<Fassung> {
    let kopf = node
        .parent()?
        .parent()?
        .join("include")
        .join("node")
        .join("node_version.h");
    if !sicher(&kopf, orte) {
        return None;
    }
    kopf_fassung(&datei_lesen(&kopf, DATEI_MAX).ok()?)
}

/// The version of the real Node `node` from the first of the three sources that gives one.
#[cfg(unix)]
#[must_use]
pub fn fassung_lesen(node: &std::path::Path, orte: &Orte) -> Option<Fassung> {
    kopf_lesen(node, orte)
        .or_else(|| ordner_fassung(node.to_str()?))
        .or_else(|| {
            if node != orte.apt_node {
                return None;
            }
            dpkg_fassung(&datei_lesen(&orte.status, orte.status_max).ok()?)
        })
}

/// The line of step 8 for the harness `harness` with the `PATH` `path` of the harness: only for `pi`, only when a Node is found
/// on that path; then the list and the version are read and [`zeile`] decides. `None`: no line.
#[cfg(unix)]
#[must_use]
pub fn hinweis(harness: &str, path: &str, orte: &Orte) -> Option<String> {
    if harness != "pi" {
        return None;
    }
    let node = node_finden(path)?;
    let liste = match datei_lesen(&orte.liste, DATEI_MAX) {
        Err(Lesefehler::Fehlt) => return None,
        Err(Lesefehler::Kaputt) => ListenLage::Kaputt,
        Ok(text) => liste_lesen(&text).map_or(ListenLage::Kaputt, ListenLage::Da),
    };
    // the version only for a valid list: a broken one gives its warning without any further file
    let fassung = matches!(liste, ListenLage::Da(_))
        .then(|| fassung_lesen(&node, orte))
        .flatten();
    zeile(&liste, fassung)
}

#[cfg(test)]
mod tests;
