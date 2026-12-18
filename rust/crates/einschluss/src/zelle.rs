//! The tool cell (decision G9-4 (c), contract 1, "Werkzeug-Zelle"): every command a harness runs for the agent starts with
//! a shell, and the enclosure lays the program `werkbank-zelle` over the shells. The cell puts its process into a Landlock
//! domain that may neither read nor execute the packages of the harnesses ([`ZELLE_VERBOTEN`]), then replaces itself by
//! the real shell. Every further child inherits the domain. The harness itself starts outside the cell (the anchor calls
//! the real shell, [`ANKER_SHELL`]), so it still reads its own package.
//!
//! Why reading too: a copy of a package (K5a, K5b), `node <package>/index.js`, `ld.so <program>`, a `memfd` with the bytes
//! of the program and `/proc/<pid>/exe` of the harness all need the bytes first. Without the right to read, none of them
//! starts (measured with a prototype on the Linux build host, 10.12.2026: 26 starts without the cell, none with it).
//!
//! Landlock is an allow list. The domain handles [`BEHANDELT`] and grants it on every entry beside the chain from `/` down
//! to each forbidden place; the folders of the chain get [`Recht::Auflisten`] only ([`regelplan`]). Writing, the network
//! and every other right are not handled: there the profile alone decides, as before.
//!
//! A rule belongs to the inode, the check walks the path of the moment. Two things keep a forbidden place from moving
//! below a granted one:
//! - [`Recht::Verschieben`] (`REFER`) is handled and never granted on a folder of the chain, so no entry of the chain
//!   leaves its folder for another one; Landlock refuses any move that would give a file more rights.
//! - A rename inside one folder of the chain keeps the inode and so its rules; but the next cell would plan with the old
//!   names. So each forbidden place carries the device and inode the starter saw on the host ([`Eintrag`]), and the cell
//!   compares them before and after it lays the rules ([`anwenden`]). A place that is missing, another inode, or a chain
//!   folder that got a rule of its own ends the cell (fail closed).
//!
//! The kernel part sits behind the narrow trait [`Landlock`]; this module holds no system call. The plan, the list file
//! and the choice of the real shell are pure and run on every platform.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::pfad::{innerhalb, normal};

/// The program of the cell in the installation (crate `einschluss`, static like the starter).
pub const ZELLE_PROGRAMM: &str = "/usr/lib/werkbank/werkbank-zelle";

/// The folder of the cell inside the enclosure, below the private `/run`: the list of forbidden places and the real
/// shells at `<folder><place of the shell>`, bound before the read-only end of the profile.
pub const ZELLE_ORDNER: &str = "/run/wb-zelle";

/// The list of forbidden places inside the enclosure ([`verboten_lesen`]), read-only, written by the starter.
pub const ZELLE_VERBOTEN: &str = "/run/wb-zelle/verboten";

/// The shell of the anchor: the real `/usr/bin/sh` of the host, outside the cell, so the harness starts unrestricted.
pub const ANKER_SHELL: &str = "/run/wb-zelle/usr/bin/sh";

/// The shells the cell lies over, and in this order their real files are bound below [`ZELLE_ORDNER`] at the same path.
/// The harnesses run their tool commands through `bash` (measured 10.12.2026: opencode `/usr/bin/bash -c`, pi
/// `/bin/bash -c`, copilot `/bin/bash --norc --noprofile -c`); `sh` covers `spawn` with a shell. `/bin` is the link to
/// `usr/bin` on every supported host (merged `/usr`). `sh` is a link (Ubuntu: to `dash`, Arch: to `bash`), and `bwrap`
/// mounts on no link ("Can't mount on symlink destination /usr/bin/sh", measured 10.12.2026 on Arch): the cell lies over
/// the real files of these shells ([`ZELLE_ZIELE`], `System::zelle_shells`).
pub const ZELLE_SHELLS: [&str; 2] = ["/usr/bin/bash", "/usr/bin/sh"];

/// The real files the cell may lie over: the targets of [`ZELLE_SHELLS`] on the supported hosts (`bash` itself, `sh` as
/// `dash` on Ubuntu and as `bash` on Arch). A host whose shells resolve elsewhere gets no cell (fail closed).
pub const ZELLE_ZIELE: [&str; 2] = ["/usr/bin/bash", "/usr/bin/dash"];

/// The folders where the host's `git` is looked up for the cell (`System::zelle_shells`): the system folders a `PATH`
/// names most often (`/bin` and `/sbin` are links to `usr/bin` and `usr/sbin`); the starter adds each `git` it finds
/// through `PATH` (`profil_zelle::pfad_lesen`). git starts the
/// programs of its configuration itself (`filter.<name>.clean`, `diff.external`, `core.pager`, `core.fsmonitor`, hooks),
/// without a shell when the command has no character of the shell; with the cell over `git` every such program inherits
/// the domain, also when the harness itself calls `git`.
pub const ZELLE_GIT_ORDNER: [&str; 4] =
    ["/usr/local/bin", "/usr/bin", "/usr/local/sbin", "/usr/sbin"];

/// `true` when `pfad` is a `git` the cell may lie over: a plain absolute path ([`normal`]) whose last part is `git`. The
/// starter finds them in [`ZELLE_GIT_ORDNER`] and in the folders of `PATH` (`profil_zelle::pfad`); the real file stands
/// below [`ZELLE_ORDNER`] at the same path ([`echte_shell`]).
#[must_use]
pub fn ist_git(pfad: &str) -> bool {
    let p = Path::new(pfad);
    normal(p) && p.file_name().is_some_and(|n| n == "git")
}

/// The exit code of the cell when it does not start a shell: the list is missing or malformed, the kernel has no Landlock,
/// a rule failed, a forbidden place moved, or the name of the shell is unknown. The same code as a command that cannot run.
pub const ZELLE_ABBRUCH: u8 = 126;

/// At most this many forbidden places.
pub const VERBOTEN_MAX: usize = 64;

/// At most this many bytes in the list file.
pub const VERBOTEN_BYTES: usize = 16384;

/// The search for the probe file ([`pruefdatei`]) looks at most at this many entries.
const PRUEF_EINTRAEGE: usize = 10_000;

/// The search for the probe file goes at most this deep below a forbidden place.
const PRUEF_TIEFE: usize = 8;

/// Why the cell starts no shell. Each variant ends the cell with [`ZELLE_ABBRUCH`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZelleFehler {
    /// The list of forbidden places is too long, not UTF-8, or a line is not `<device> <inode> <plain absolute path>`.
    ListeUngueltig,
    /// A folder of the chain cannot be listed.
    NichtLesbar(PathBuf),
    /// A forbidden place is missing or is another inode than the starter saw, or a folder of the chain got a rule.
    Vertauscht(PathBuf),
    /// The kernel has no Landlock with the rights of [`BEHANDELT`] (or it is switched off).
    LandlockFehlt,
    /// The kernel refused the rule set, a rule or the restriction.
    LandlockAbgelehnt(&'static str),
    /// The cell runs under a place that is not a shell of [`ZELLE_SHELLS`] (or `dash`, the target of `sh` on Ubuntu).
    ShellUnbekannt,
    /// The real shell did not start.
    ShellFehlt,
}

impl ZelleFehler {
    /// The line the cell writes to standard error before it ends with [`ZELLE_ABBRUCH`].
    #[must_use]
    pub fn meldung(&self) -> String {
        let grund = match self {
            ZelleFehler::ListeUngueltig => {
                "the list of forbidden places is missing or malformed".to_owned()
            }
            ZelleFehler::NichtLesbar(p) => format!("cannot list {}", p.display()),
            ZelleFehler::Vertauscht(p) => format!("{} moved or swapped", p.display()),
            ZelleFehler::LandlockFehlt => {
                "the kernel has no Landlock with the rights of the cell".to_owned()
            }
            ZelleFehler::LandlockAbgelehnt(was) => format!("the kernel refused the {was}"),
            ZelleFehler::ShellUnbekannt => "not laid over a known shell".to_owned(),
            ZelleFehler::ShellFehlt => "the real shell did not start".to_owned(),
        };
        format!("werkbank-zelle: {grund}")
    }
}

/// A right the domain handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Recht {
    /// Read a file (`LANDLOCK_ACCESS_FS_READ_FILE`).
    Lesen,
    /// List a folder (`LANDLOCK_ACCESS_FS_READ_DIR`).
    Auflisten,
    /// Execute a file (`LANDLOCK_ACCESS_FS_EXECUTE`).
    Ausfuehren,
    /// Link or move an entry to another folder (`LANDLOCK_ACCESS_FS_REFER`, Landlock ABI 2); a right of folders only.
    Verschieben,
}

/// The rights the domain handles: everything not granted by a rule is refused for these four.
pub const BEHANDELT: [Recht; 4] = [
    Recht::Lesen,
    Recht::Auflisten,
    Recht::Ausfuehren,
    Recht::Verschieben,
];

/// The rights of a file: a rule on a file grants no right of folders.
pub const DATEI_RECHTE: [Recht; 2] = [Recht::Lesen, Recht::Ausfuehren];

/// The kind of an entry of a folder, as the lister sees it without following a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Art {
    /// A folder.
    Ordner,
    /// Anything that is neither a folder nor a link: a file, a socket, a device.
    Datei,
    /// A symbolic link: no rule, Landlock checks the place it resolves to.
    Verweis,
}

/// Device and inode of a place, as `lstat` gives them (a bind mount keeps both).
pub type Kennung = (u64, u64);

/// One line of the list: a forbidden place inside the enclosure and the device and inode of its source on the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eintrag {
    /// The place inside the enclosure.
    pub pfad: PathBuf,
    /// Device and inode the starter saw.
    pub kennung: Kennung,
}

/// One rule of the plan: the rights granted on `pfad` and everything below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    /// The place.
    pub pfad: PathBuf,
    /// The rights granted there, sorted.
    pub rechte: Vec<Recht>,
}

/// The kernel part of the cell. The tests use a record; the program the crate `landlock`.
pub trait Landlock {
    /// The rule set under construction.
    type Satz;
    /// A new rule set that handles [`BEHANDELT`], refused when the kernel cannot handle all of them.
    ///
    /// # Errors
    /// [`ZelleFehler::LandlockFehlt`] without Landlock or without `REFER`, else [`ZelleFehler::LandlockAbgelehnt`].
    fn anlegen(&mut self) -> Result<Self::Satz, ZelleFehler>;
    /// Opens the place of `regel` without following a link and adds the rule; a file gets only [`DATEI_RECHTE`]. Returns
    /// the device and inode of the opened place, or `None` when it is gone or a link by now (then there is no rule).
    ///
    /// # Errors
    /// [`ZelleFehler::LandlockAbgelehnt`] when the kernel refuses the rule.
    fn regel(
        &mut self,
        satz: &mut Self::Satz,
        regel: &Regel,
    ) -> Result<Option<Kennung>, ZelleFehler>;
    /// Restricts the calling process to `satz`; its children inherit the domain.
    ///
    /// # Errors
    /// [`ZelleFehler::LandlockAbgelehnt`] when the kernel refuses (among them a seventeenth layer).
    fn einschraenken(&mut self, satz: Self::Satz) -> Result<(), ZelleFehler>;
}

/// What the cell needs of the file system, never following a link.
pub trait Dateisystem {
    /// The entries of `ordner` (names, not paths) with their kind.
    ///
    /// # Errors
    /// Any fault of the listing.
    fn auflisten(&mut self, ordner: &Path) -> std::io::Result<Vec<(OsString, Art)>>;
    /// Kind, device and inode of `pfad` (`lstat`: a link in the last part is the link, links before it are followed),
    /// `None` when it is missing.
    fn eintrag(&mut self, pfad: &Path) -> Option<(Art, Kennung)>;
    /// Tries to open `datei` for reading.
    fn probe(&mut self, datei: &Path) -> Probe;
    /// The real path of `pfad` with every link followed (`canonicalize`), `None` when it does not resolve.
    fn aufloesen(&mut self, pfad: &Path) -> Option<PathBuf>;
}

/// What opening the probe file for reading gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// It opened: the process is outside the domain.
    Offen,
    /// It failed with `EACCES` although its mode lets every user read it: the process runs in the domain.
    Verweigert,
    /// Any other result (missing, a link, a mode without the right of others to read, another fault): the cell cannot
    /// tell and restricts.
    Anders,
}

/// What the cell did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Anwendung {
    /// The list is empty: no package to protect, no domain.
    Nichts,
    /// The process was outside the domain and is restricted now, with this many rules.
    Eingeschraenkt(usize),
    /// The process already ran in the domain ([`Probe::Verweigert`]): no further layer.
    SchonInDerZelle,
    /// Only in the test build (feature `pruefbau`, [`anwenden_mit`]): the first argument is a forbidden place that is a
    /// file (a stand-in harness of the test world that is a shell script), no domain holds yet ([`Probe::Offen`]), and no
    /// variable that `bash` reads at its start is set. No domain; the shells it starts lay it.
    #[cfg(feature = "pruefbau")]
    Harness,
}

/// Reads the list file of the cell: one line `<device> <inode> <path>` per forbidden place, each ending with LF; the
/// numbers decimal without sign or leading zero, the path plain ([`normal`]); at most [`VERBOTEN_MAX`] lines and
/// [`VERBOTEN_BYTES`] bytes; no place twice. The empty file is the empty list.
///
/// # Errors
/// [`ZelleFehler::ListeUngueltig`] as above.
pub fn verboten_lesen(bytes: &[u8]) -> Result<Vec<Eintrag>, ZelleFehler> {
    let ungueltig = ZelleFehler::ListeUngueltig;
    if bytes.len() > VERBOTEN_BYTES {
        return Err(ungueltig);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| ZelleFehler::ListeUngueltig)?;
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let rumpf = text.strip_suffix('\n').ok_or(ZelleFehler::ListeUngueltig)?;
    let mut liste: Vec<Eintrag> = Vec::new();
    for zeile in rumpf.split('\n') {
        let mut teile = zeile.splitn(3, ' ');
        let (Some(g), Some(k), Some(p)) = (teile.next(), teile.next(), teile.next()) else {
            return Err(ZelleFehler::ListeUngueltig);
        };
        let pfad = PathBuf::from(p);
        let kennung = (zahl(g)?, zahl(k)?);
        if !normal(&pfad) || liste.iter().any(|e| e.pfad == pfad) {
            return Err(ZelleFehler::ListeUngueltig);
        }
        liste.push(Eintrag { pfad, kennung });
    }
    if liste.len() > VERBOTEN_MAX {
        return Err(ZelleFehler::ListeUngueltig);
    }
    Ok(liste)
}

/// Reads the list file of the cell from `quelle` ([`verboten_lesen`]): one byte more than [`VERBOTEN_BYTES`] is read,
/// so a longer file is seen and refused.
///
/// # Errors
/// [`ZelleFehler::ListeUngueltig`] when `quelle` cannot be read or the list is not valid.
pub fn liste_lesen(quelle: impl std::io::Read) -> Result<Vec<Eintrag>, ZelleFehler> {
    use std::io::Read;
    let mut bytes = Vec::new();
    quelle
        .take(VERBOTEN_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ZelleFehler::ListeUngueltig)?;
    verboten_lesen(&bytes)
}

/// A decimal number of the list: digits only, no leading zero unless it is `0`.
fn zahl(text: &str) -> Result<u64, ZelleFehler> {
    let form = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    if !form {
        return Err(ZelleFehler::ListeUngueltig);
    }
    text.parse().map_err(|_| ZelleFehler::ListeUngueltig)
}

/// The text of the list file ([`verboten_lesen`] reads it back to the same list).
///
/// # Errors
/// [`ZelleFehler::ListeUngueltig`] when the list could not be read back: too long, a path not plain, a place twice.
pub fn verboten_schreiben(liste: &[Eintrag]) -> Result<String, ZelleFehler> {
    let mut text = String::new();
    for e in liste {
        let pfad = e.pfad.to_str().ok_or(ZelleFehler::ListeUngueltig)?;
        // writing into a String does not fail
        let _ = writeln!(text, "{} {} {pfad}", e.kennung.0, e.kennung.1);
    }
    verboten_lesen(text.as_bytes())?;
    Ok(text)
}

/// The forbidden places without those below another one: a place inside a forbidden place is covered already, and in
/// the chain it would hand out the rights of its siblings.
fn ohne_eingeschlossene(verboten: &[PathBuf]) -> Vec<PathBuf> {
    let mut aussen: Vec<PathBuf> = verboten
        .iter()
        .filter(|v| !verboten.iter().any(|w| w != *v && innerhalb(v, w)))
        .cloned()
        .collect();
    aussen.sort();
    aussen.dedup();
    aussen
}

/// The folders of the chain: every folder above a forbidden place, `/` included, sorted.
fn kette(verboten: &[PathBuf]) -> Vec<PathBuf> {
    let mut k: Vec<PathBuf> = verboten
        .iter()
        .flat_map(|v| v.ancestors().skip(1).map(Path::to_path_buf))
        .collect();
    k.sort();
    k.dedup();
    k
}

/// The rules of the domain for the forbidden places `verboten`. Each folder of the chain is listed once: every entry that
/// is neither in the chain nor forbidden nor a link gets [`BEHANDELT`] (a file [`DATEI_RECHTE`]); then each folder of
/// the chain gets [`Recht::Auflisten`] on itself. A forbidden place that does not exist gets no rule, like every other
/// missing place.
///
/// `Auflisten` on a folder of the chain reaches below it, so the names inside a forbidden folder stay visible; its files
/// can be neither read nor executed.
///
/// # Errors
/// [`ZelleFehler::ListeUngueltig`] for an empty list or a path that is not plain, [`ZelleFehler::NichtLesbar`] when a
/// folder of the chain cannot be listed (fail closed).
pub fn regelplan(
    verboten: &[PathBuf],
    fs: &mut impl Dateisystem,
) -> Result<Vec<Regel>, ZelleFehler> {
    if verboten.is_empty() || verboten.iter().any(|v| !normal(v)) {
        return Err(ZelleFehler::ListeUngueltig);
    }
    let verboten = ohne_eingeschlossene(verboten);
    let kette = kette(&verboten);
    let mut regeln = Vec::new();
    for ordner in &kette {
        let mut eintraege = fs
            .auflisten(ordner)
            .map_err(|_| ZelleFehler::NichtLesbar(ordner.clone()))?;
        eintraege.sort();
        for (name, art) in eintraege {
            let pfad = ordner.join(&name);
            if art == Art::Verweis || kette.contains(&pfad) || verboten.contains(&pfad) {
                continue;
            }
            let rechte = match art {
                Art::Ordner => BEHANDELT.to_vec(),
                _ => DATEI_RECHTE.to_vec(),
            };
            regeln.push(Regel { pfad, rechte });
        }
    }
    for ordner in kette {
        regeln.push(Regel {
            pfad: ordner,
            rechte: vec![Recht::Auflisten],
        });
    }
    Ok(regeln)
}

/// The probe file: the first file (sorted, depth first, at most [`PRUEF_TIEFE`] levels and [`PRUEF_EINTRAEGE`] entries)
/// below the first forbidden place, or the place itself when it is a file. Inside the domain it does not open, outside
/// it does ([`Probe`]). `None` when no file is found; the cell then always restricts. A wrong answer only costs a layer:
/// the cell restricts unless the probe is [`Probe::Verweigert`], which the agent cannot cause on a read-only package.
pub fn pruefdatei(verboten: &[PathBuf], fs: &mut impl Dateisystem) -> Option<PathBuf> {
    let erster = ohne_eingeschlossene(verboten).into_iter().next()?;
    let eltern = erster.parent()?;
    let name = erster.file_name()?;
    let art = fs
        .auflisten(eltern)
        .ok()?
        .into_iter()
        .find(|(n, _)| *n == *name)
        .map(|(_, a)| a)?;
    match art {
        Art::Datei => Some(erster),
        Art::Verweis => None,
        Art::Ordner => {
            let mut gesehen = 0;
            suche(&erster, 0, &mut gesehen, fs)
        }
    }
}

fn suche(
    ordner: &Path,
    tiefe: usize,
    gesehen: &mut usize,
    fs: &mut impl Dateisystem,
) -> Option<PathBuf> {
    if tiefe >= PRUEF_TIEFE {
        return None;
    }
    let mut eintraege = fs.auflisten(ordner).ok()?;
    eintraege.sort();
    for (name, art) in eintraege {
        *gesehen += 1;
        if *gesehen > PRUEF_EINTRAEGE {
            return None;
        }
        let pfad = ordner.join(&name);
        match art {
            Art::Datei => return Some(pfad),
            Art::Ordner => {
                if let Some(d) = suche(&pfad, tiefe + 1, gesehen, fs) {
                    return Some(d);
                }
            }
            Art::Verweis => {}
        }
    }
    None
}

/// Each forbidden place is no link and has the device and inode the starter saw; each folder of the chain is a folder,
/// not a link (checked one by one, so no part of a path is a link); and none of them is among the places that got rights
/// (`vergeben`). Then the folders above each forbidden place are exactly the folders of the chain, none with a right of
/// its own.
fn orte_pruefen(
    liste: &[Eintrag],
    kette: &[PathBuf],
    vergeben: &[Kennung],
    fs: &mut impl Dateisystem,
) -> Result<(), ZelleFehler> {
    for e in liste {
        match fs.eintrag(&e.pfad) {
            Some((art, k)) if art != Art::Verweis && k == e.kennung && !vergeben.contains(&k) => {}
            _ => return Err(ZelleFehler::Vertauscht(e.pfad.clone())),
        }
    }
    for ordner in kette {
        match fs.eintrag(ordner) {
            Some((Art::Ordner, k)) if !vergeben.contains(&k) => {}
            _ => return Err(ZelleFehler::Vertauscht(ordner.clone())),
        }
    }
    Ok(())
}

/// The cell: checks the forbidden places and the chain ([`orte_pruefen`]), checks whether the process runs in the domain
/// already (its probe file is [`Probe::Verweigert`]) and, if not, lays the domain of [`regelplan`] over it. Landlock
/// allows at most 16 layers, so a shell in a shell adds none. After the restriction it checks the places and the chain
/// again, now also that none of them got a right (a folder swapped for a sibling while the rules were laid).
///
/// # Errors
/// Each [`ZelleFehler`] of the plan, of the checks or of [`Landlock`]; the caller then starts no shell (fail closed).
pub fn anwenden(
    liste: &[Eintrag],
    fs: &mut impl Dateisystem,
    ll: &mut impl Landlock,
) -> Result<Anwendung, ZelleFehler> {
    if liste.is_empty() {
        return Ok(Anwendung::Nichts);
    }
    let verboten: Vec<PathBuf> = liste.iter().map(|e| e.pfad.clone()).collect();
    let kette = kette(&ohne_eingeschlossene(&verboten));
    orte_pruefen(liste, &kette, &[], fs)?;
    if let Some(datei) = pruefdatei(&verboten, fs)
        && fs.probe(&datei) == Probe::Verweigert
    {
        return Ok(Anwendung::SchonInDerZelle);
    }
    let regeln = regelplan(&verboten, fs)?;
    let mut satz = ll.anlegen()?;
    let mut vergeben: Vec<Kennung> = Vec::new();
    for r in regeln.iter().filter(|r| r.rechte != [Recht::Auflisten]) {
        vergeben.extend(ll.regel(&mut satz, r)?);
    }
    for r in regeln.iter().filter(|r| r.rechte == [Recht::Auflisten]) {
        ll.regel(&mut satz, r)?;
    }
    ll.einschraenken(satz)?;
    orte_pruefen(liste, &kette, &vergeben, fs)?;
    Ok(Anwendung::Eingeschraenkt(regeln.len()))
}

/// The variables `bash` (and `sh`) read at their start: a start file, options, the trace prompt. A function from the
/// environment comes as `BASH_FUNC_<name>%%`. The cell removes each before it starts the real program, in both builds
/// ([`ohne_start_variablen`]): a start file of the agent would run before the command of the harness.
pub const SHELL_START_VARIABLEN: [&str; 5] = ["BASH_ENV", "ENV", "SHELLOPTS", "BASHOPTS", "PS4"];

/// `true` when the shell reads `name` at its start ([`SHELL_START_VARIABLEN`], `BASH_FUNC_*`); a name that is not UTF-8
/// counts too (fail closed).
#[must_use]
pub fn liest_die_shell(name: &std::ffi::OsStr) -> bool {
    name.to_str()
        .is_none_or(|n| SHELL_START_VARIABLEN.contains(&n) || n.starts_with("BASH_FUNC_"))
}

/// The names of `umgebung` the cell removes before the real program starts ([`liest_die_shell`]), in their order.
#[must_use]
pub fn ohne_start_variablen(umgebung: &[OsString]) -> Vec<&OsString> {
    umgebung.iter().filter(|n| liest_die_shell(n)).collect()
}

/// The cell of the test build (feature `pruefbau`): [`anwenden`] with one exception for the stand-in harnesses of the test
/// world that are shell scripts. The delivery build has no exception (the package builds without `pruefbau`). No domain
/// ([`Anwendung::Harness`]) only when all of this holds: `skript` (the first argument) resolves (`canonicalize`) to exactly
/// a place of the list, that place is a file, the probe file opens ([`Probe::Offen`], so no domain of the list holds), and
/// no name of `umgebung` is read by the shell at its start ([`liest_die_shell`]). Everything else goes to [`anwenden`].
///
/// # Errors
/// As [`anwenden`].
#[cfg(feature = "pruefbau")]
pub fn anwenden_mit(
    liste: &[Eintrag],
    skript: Option<&Path>,
    umgebung: &[OsString],
    fs: &mut impl Dateisystem,
    ll: &mut impl Landlock,
) -> Result<Anwendung, ZelleFehler> {
    if !liste.is_empty() && !umgebung.iter().any(|n| liest_die_shell(n)) {
        let verboten: Vec<PathBuf> = liste.iter().map(|e| e.pfad.clone()).collect();
        let kette = kette(&ohne_eingeschlossene(&verboten));
        orte_pruefen(liste, &kette, &[], fs)?;
        let offen = pruefdatei(&verboten, fs).is_some_and(|d| fs.probe(&d) == Probe::Offen);
        let harness = skript.and_then(|s| fs.aufloesen(s)).is_some_and(|echt| {
            verboten.contains(&echt) && matches!(fs.eintrag(&echt), Some((Art::Datei, _)))
        });
        if offen && harness {
            return Ok(Anwendung::Harness);
        }
    }
    anwenden(liste, fs, ll)
}

/// The real program for the cell that runs as `exe` (the target of `/proc/self/exe`: the place the cell is laid over,
/// never argv). A shell of [`ZELLE_SHELLS`] or a `git` ([`ist_git`]) gives its real file below [`ZELLE_ORDNER`];
/// `/usr/bin/dash` gives the real `sh`, because the cell lies over `dash` only as the target of the link `sh`. Plain
/// logic, the same on every system.
///
/// # Errors
/// [`ZelleFehler::ShellUnbekannt`] for every other place.
pub fn echte_shell(exe: &Path) -> Result<PathBuf, ZelleFehler> {
    let shell = match exe.to_str() {
        Some("/usr/bin/dash") => "/usr/bin/sh",
        Some(s) if ZELLE_SHELLS.contains(&s) || ist_git(s) => s,
        _ => return Err(ZelleFehler::ShellUnbekannt),
    };
    Ok(PathBuf::from(format!("{ZELLE_ORDNER}{shell}")))
}

/// The program `werkbank-zelle`: reads [`ZELLE_VERBOTEN`], lays the domain ([`anwenden`]) and replaces itself by the real
/// shell ([`echte_shell`]) with the same arguments, the same first argument and the same environment. Returns only on a
/// fault, with [`ZELLE_ABBRUCH`] after one line on standard error; on every system but Linux always.
#[must_use]
pub fn hauptprogramm() -> u8 {
    // one body with a `cfg` block per system: cargo-mutants does not evaluate `cfg` (see `starter::selbsttest_lauf`)
    #[cfg(target_os = "linux")]
    let fehler = linux::starten();
    #[cfg(not(target_os = "linux"))]
    let fehler = ZelleFehler::LandlockFehlt;
    let mut err = std::io::stderr();
    // nothing else to do when standard error is closed: the exit code says it
    let _ = std::io::Write::write_all(&mut err, format!("{}\n", fehler.meldung()).as_bytes());
    ZELLE_ABBRUCH
}

/// `true` when the kernel can hold the domain of the cell: a rule set that handles [`BEHANDELT`] can be made (Landlock
/// ABI 2 or later, enabled). It restricts nothing. `false` on every system but Linux. The check of the starter before a
/// start with a cell (`Fehler::LandlockFehlt`).
#[must_use]
pub fn landlock_verfuegbar() -> bool {
    // one body with a `cfg` block per system: cargo-mutants does not evaluate `cfg`
    #[cfg(target_os = "linux")]
    let da = linux::Kern.anlegen().is_ok();
    #[cfg(not(target_os = "linux"))]
    let da = false;
    da
}

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(test)]
mod tests;
