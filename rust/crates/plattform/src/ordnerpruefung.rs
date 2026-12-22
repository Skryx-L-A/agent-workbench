//! The product folder of the MSI, made and checked by the small program `wb-ordner` (package contract, part B, addendum "Liste
//! des Produktordners", decision of the orchestrator, 05.12.2026, after finding W2).
//!
//! The MSI runs `wb-ordner.exe` from its table `Binary` (custom action type 2, deferred, as `SYSTEM`), never a program of the
//! product folder: a library that is not among the `KnownDLLs` would come from that folder first. The program has three modes, each with the
//! folder as its only argument (`[INSTALLFOLDER]`, with its trailing `\`):
//!
//! - `--anlegen <ordner>` before `CreateFolders`, only at a first installation: it opens the drive and every folder on the way
//!   by handle, relative to the handle before it, without following a reparse point, holds them open without sharing deletion,
//!   checks owner and list of each, and makes the last step relative to its parent handle with the descriptor [`ORDNER_RECHTE`]
//!   given at creation. An existing folder ([`BESTEHT`]), a missing parent and every other deviation stop the installation.
//! - `--pruefen <ordner>` right after `InstallFiles`, only at a first installation: the same way to the folder, then owner and
//!   list of the folder and of every entry below it, no reparse point, and exactly the files of `manifest.json` with their
//!   sha256. It checks the result of the MSI; it is no defence against a folder written before: that defence is the stop on an
//!   existing folder.
//! - `--zurueck <ordner>`, the rollback of `--anlegen`: it removes the folder only when it is empty, no reparse point, and
//!   carries exactly the owner and list of [`ORDNER_RECHTE`]; every other folder stays.
//! - `--angleichen <ordner> <sha256>` right after `InstallFiles`, only at an upgrade (decision of the orchestrator, 08.12.2026,
//!   after the measurement of an upgrade from a version with an inherited list): the installer sets [`ORDNER_RECHTE`] on the
//!   folder alone, and the folders below it keep the old entries as a protected copy. This mode sets the list of the folder and
//!   of every entry below it by handle, checks the whole tree and every file of `manifest.json`, whose sha256 the MSI gives
//!   ([`angleichen`]), and below `bin\` and `lib\` no entry the manifest does not name (decision of the orchestrator,
//!   18.12.2026). Any deviation stops the upgrade.
//!
//! This module is the pure part: the call, the rules of a path and of a manifest, the reading and the comparison of the
//! descriptors in SDDL, SHA-256, and the course of the three modes over a system part ([`System`]). The system part under
//! Windows stands in `sys/ordner_windows.rs` (unsafe only below `src/sys`); the tests give a stand-in.
//!
//! The exit codes: 0 success; 64 an unknown call; 69 not under Windows; 70 a call of the system failed ([`SYSTEMAUFRUF`]); 71 a
//! folder is not as this module requires ([`ORT`]); 73 the folder exists already at `--anlegen` ([`BESTEHT`]).

// The Linux build has no system part, so the course of the modes is used by the tests alone there.
#![cfg_attr(not(windows), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::ExitCode;

#[cfg(windows)]
#[allow(unsafe_code)]
#[path = "sys/ordner_windows.rs"]
mod windows;

#[cfg(test)]
#[path = "ordnerpruefung/tests.rs"]
mod tests;

/// The descriptor of the product folder, the same text as `ORDNER_RECHTE` in `rust/paket/bau.py`: owner the administrators,
/// group `SYSTEM`, a protected DACL with `SYSTEM` and the administrators full, the users, OWNER RIGHTS, ALL APPLICATION
/// PACKAGES (`AC`) and ALL RESTRICTED APPLICATION PACKAGES (`S-1-15-2-2`) read and execute, each inherited by folders and
/// files. The two entries of the app containers are the ones Windows gives `C:\Program Files` (decision of the orchestrator,
/// 11.12.2026): an enclosed run executes the programs without a grant per project. alt: without the two entries.
pub(crate) const ORDNER_RECHTE: &str = "O:BAG:SYD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)(A;OICI;0x1200a9;;;AC)(A;OICI;0x1200a9;;;S-1-15-2-2)";

/// The name of the manifest in the product folder.
pub(crate) const MANIFEST: &str = "manifest.json";
/// The largest manifest (package contract, section "Manifest").
pub(crate) const MANIFEST_HOECHSTENS: u64 = 1_048_576;
/// The longest path of a file in the manifest.
pub(crate) const PFAD_HOECHSTENS: usize = 200;
/// The most files in the manifest.
pub(crate) const DATEIEN_HOECHSTENS: usize = 2000;
/// The largest file in the manifest.
pub(crate) const GROESSE_HOECHSTENS: u64 = 2_147_483_647;
/// The most entries below the product folder that `--pruefen` reads.
pub(crate) const EINTRAEGE_HOECHSTENS: usize = 4096;
/// The deepest level below the product folder that `--pruefen` reads.
pub(crate) const TIEFE_HOECHSTENS: usize = 16;
/// The most steps of the path of the folder below the drive.
pub(crate) const STUFEN_HOECHSTENS: usize = 32;

/// `FILE_ATTRIBUTE_DIRECTORY`.
pub(crate) const ATTR_ORDNER: u32 = 0x10;
/// `FILE_ATTRIBUTE_REPARSE_POINT`.
pub(crate) const ATTR_UMLENKUNG: u32 = 0x400;

/// The exit code of an unknown call (`EX_USAGE`).
pub(crate) const AUFRUF: u8 = 64;
/// The exit code outside Windows (`EX_UNAVAILABLE`).
#[cfg(not(windows))]
pub(crate) const NICHT_WINDOWS: u8 = 69;
/// A call of the system failed (`EX_SOFTWARE`).
pub(crate) const SYSTEMAUFRUF: u8 = 70;
/// A folder or an entry is not as this module requires (`EX_OSERR`).
pub(crate) const ORT: u8 = 71;
/// The product folder exists already at `--anlegen` (`EX_CANTCREAT`).
pub(crate) const BESTEHT: u8 = 73;

/// The number a system part gives for a missing entry (`ERROR_FILE_NOT_FOUND`).
pub(crate) const FEHLT_DATEI: u32 = 2;
/// The number a system part gives for a missing folder on the way (`ERROR_PATH_NOT_FOUND`).
pub(crate) const FEHLT_WEG: u32 = 3;
/// The number a system part gives for an existing entry (`ERROR_ALREADY_EXISTS`).
pub(crate) const BESTEHT_ZAHL: u32 = 183;

/// The first event ID of the program under the source `wb-plattform`: 200 plus the exit code, the range of the setup.
pub(crate) const EREIGNIS_BASIS: u32 = 200;

/// The line of an unknown call, without its LF.
pub(crate) const FALSCH_ZEILE: &str = "wb-ordner: unbekannter Aufruf; erlaubt sind --anlegen <ordner>, --pruefen <ordner>, --zurueck <ordner> und --angleichen <ordner> <sha256>";
/// The line outside Windows, without its LF.
#[cfg(not(windows))]
pub(crate) const NICHT_WINDOWS_ZEILE: &str =
    "wb-ordner: das Programm laeuft nur unter Windows (als SYSTEM, aus dem Installer)";

// ---- the call -------------------------------------------------------------------------------------------------------------

/// A mode of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modus {
    /// `--anlegen`: make the product folder with its descriptor.
    Anlegen,
    /// `--pruefen`: check the product folder after `InstallFiles`.
    Pruefen,
    /// `--zurueck`: the rollback of `--anlegen`.
    Zurueck,
    /// `--angleichen <ordner> <sha256>`: at an upgrade, set the list of the folder and of every entry below it, then check the
    /// whole tree and every file of `manifest.json`, whose sha256 the MSI gives in the call.
    Angleichen([u8; 32]),
}

impl Modus {
    /// The word of the call.
    #[must_use]
    pub(crate) fn wort(self) -> &'static str {
        match self {
            Modus::Anlegen => "--anlegen",
            Modus::Pruefen => "--pruefen",
            Modus::Zurueck => "--zurueck",
            Modus::Angleichen(_) => "--angleichen",
        }
    }
}

/// The folder of a call: the drive letter (upper case) and the steps of the path below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ziel {
    /// The drive letter, `A` to `Z`.
    pub laufwerk: u8,
    /// The names of the folders from the drive down to the product folder, at least one.
    pub stufen: Vec<String>,
}

/// Whether `name` is one step of a path that the program opens by name relative to its folder: not empty, not `.` or `..`,
/// no character below 0x20 and none of `\ / : * ? " < > |`, and no `.` or space at its end (Win32 would cut them off, the
/// relative open does not).
#[must_use]
pub(crate) fn stufe_gut(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with('.')
        && !name.ends_with(' ')
        && !name
            .chars()
            .any(|c| u32::from(c) < 0x20 || "\\/:*?\"<>|".contains(c))
}

/// The folder of the argument `text`: exactly `X:\step\…\step\`, a drive letter, at least one step, each step [`stufe_gut`],
/// exactly one `\` at the end (the Windows Installer ends every folder property with it), at most [`STUFEN_HOECHSTENS`] steps.
/// Every other form (a share, `\\?\`, a relative path, a `/`) is `None`.
#[must_use]
pub(crate) fn ziel(text: &str) -> Option<Ziel> {
    let [laufwerk, b':', b'\\', ..] = *text.as_bytes() else {
        return None;
    };
    if !laufwerk.is_ascii_alphabetic() {
        return None;
    }
    let innen = text[3..].strip_suffix('\\')?;
    let stufen: Vec<String> = innen.split('\\').map(str::to_owned).collect();
    if stufen.len() > STUFEN_HOECHSTENS || !stufen.iter().all(|s| stufe_gut(s)) {
        return None;
    }
    Some(Ziel {
        laufwerk: laufwerk.to_ascii_uppercase(),
        stufen,
    })
}

/// The mode and the folder of the arguments after the name of the program: a mode and the folder, for `--angleichen` also the
/// sha256 of `manifest.json` (64 hex digits in lower case, [`hex_lesen`]); `None` for every other call, also for an argument
/// that is no UTF-8.
#[must_use]
pub(crate) fn aufruf(argumente: &[OsString]) -> Option<(Modus, Ziel)> {
    let (modus, pfad) = match argumente {
        [modus, pfad] => (
            match modus.to_str()? {
                "--anlegen" => Modus::Anlegen,
                "--pruefen" => Modus::Pruefen,
                "--zurueck" => Modus::Zurueck,
                _ => return None,
            },
            pfad,
        ),
        [modus, pfad, sha] if modus.to_str()? == "--angleichen" => {
            (Modus::Angleichen(hex_lesen(sha.to_str()?)?), pfad)
        }
        _ => return None,
    };
    Some((modus, ziel(pfad.to_str()?)?))
}

// ---- the end of a run -----------------------------------------------------------------------------------------------------

/// The end of a run other than success: the exit code, a fixed word, a number (a Win32 code or 0) and the path of the entry
/// relative to the product folder, where one is concerned (`""` is the folder itself).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fehler {
    /// The exit code.
    pub code: u8,
    /// The fixed word of the cause.
    pub schritt: &'static str,
    /// The Win32 code or the `NTSTATUS` of a failed call, or 0.
    pub zahl: u32,
    /// The entry, relative to the product folder; in the event only at `--angleichen` ([`Fehler::ereignis_text`]).
    pub pfad: Option<String>,
}

impl Fehler {
    /// A deviation of the entry `pfad` (code [`ORT`]).
    #[must_use]
    pub(crate) fn ort(schritt: &'static str, pfad: &str) -> Self {
        Self {
            code: ORT,
            schritt,
            zahl: 0,
            pfad: Some(anzeige(pfad)),
        }
    }

    /// A failed call of the system in the step `schritt` (code [`SYSTEMAUFRUF`]).
    #[must_use]
    pub(crate) fn system(schritt: &'static str, zahl: u32) -> Self {
        Self {
            code: SYSTEMAUFRUF,
            schritt,
            zahl,
            pfad: None,
        }
    }

    /// The line on stderr: `wb-ordner --pruefen: 71 ordner.zusatz bin/x.dll (Fehler 0)`.
    #[must_use]
    pub(crate) fn zeile(&self, modus: Modus) -> String {
        let pfad = self.pfad.as_ref().map_or(String::new(), |p| {
            if p.is_empty() {
                " .".to_owned()
            } else {
                format!(" {p}")
            }
        });
        format!(
            "wb-ordner {}: {} ordner.{}{pfad} (Fehler {})",
            modus.wort(),
            self.code,
            self.schritt,
            self.zahl
        )
    }

    /// The text of the event: as [`Fehler::zeile`], without the path (every logged-in user reads the log). One exception: at
    /// `--angleichen` the event names the path, as [`anzeige`] shortens it, so that the IT finds the entry that stops the
    /// upgrade (an entry of another owner, a changed file; decision of the orchestrator, 08.12.2026). The MSI log shows only
    /// the exit code of the action.
    #[must_use]
    pub(crate) fn ereignis_text(&self, modus: Modus) -> String {
        if matches!(modus, Modus::Angleichen(_)) {
            return self.zeile(modus);
        }
        format!(
            "wb-ordner {}: {} ordner.{} (Fehler {})",
            modus.wort(),
            self.code,
            self.schritt,
            self.zahl
        )
    }

    /// The event ID: [`EREIGNIS_BASIS`] plus the exit code.
    #[must_use]
    pub(crate) fn ereignis_id(&self) -> u32 {
        EREIGNIS_BASIS + u32::from(self.code)
    }
}

/// A path for a line: only `[A-Za-z0-9._/-]` stay, every other character becomes `?`, at most [`PFAD_HOECHSTENS`] characters. A
/// name an attacker chose never reaches the console or the log as it stands.
#[must_use]
pub(crate) fn anzeige(pfad: &str) -> String {
    pfad.chars()
        .take(PFAD_HOECHSTENS)
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._/-".contains(c) {
                c
            } else {
                '?'
            }
        })
        .collect()
}

// ---- SDDL -----------------------------------------------------------------------------------------------------------------

/// One entry of a DACL in SDDL, with the SID in its short form ([`sid_kurz`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Ace {
    /// The type (`A`, `D`, …).
    pub art: String,
    /// The flags in pairs of letters (`CI`, `ID`, `IO`, `OI`, …), sorted.
    pub schalter: Vec<String>,
    /// The access mask.
    pub maske: u32,
    /// The SID, short form.
    pub sid: String,
}

/// Owner, group, flags and entries of a descriptor in SDDL (the SACL is not read).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sd {
    /// The owner, short form; `None` without `O:`.
    pub besitzer: Option<String>,
    /// The primary group, short form; `None` without `G:`.
    pub gruppe: Option<String>,
    /// The flags of the DACL (`P`, `AI`, `AR`), sorted.
    pub schalter: Vec<String>,
    /// The entries of the DACL in their order.
    pub aces: Vec<Ace>,
}

/// The rights of SDDL as letters, with their values (`sddl.h`).
const RECHTE_BUCHSTABEN: [(&str, u32); 27] = [
    ("GA", 0x1000_0000),
    ("GR", 0x8000_0000),
    ("GW", 0x4000_0000),
    ("GX", 0x2000_0000),
    ("RC", 0x0002_0000),
    ("SD", 0x0001_0000),
    ("WD", 0x0004_0000),
    ("WO", 0x0008_0000),
    ("RP", 0x10),
    ("WP", 0x20),
    ("CC", 0x1),
    ("DC", 0x2),
    ("LC", 0x4),
    ("SW", 0x8),
    ("LO", 0x80),
    ("DT", 0x40),
    ("CR", 0x100),
    ("FA", 0x001F_01FF),
    ("FR", 0x0012_0089),
    ("FW", 0x0012_0116),
    ("FX", 0x0012_00A0),
    ("KA", 0x000F_003F),
    ("KR", 0x0002_0019),
    ("KW", 0x0002_0006),
    ("KX", 0x0002_0019),
    ("NR", 0x1),
    ("NW", 0x2),
];

/// The access mask of `rechte`: `0x…` in hexadecimal, or pairs of letters of SDDL. `None` for an empty text, an unknown pair
/// or a number that does not fit.
#[must_use]
pub(crate) fn maske(rechte: &str) -> Option<u32> {
    if let Some(hex) = rechte
        .strip_prefix("0x")
        .or_else(|| rechte.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).ok();
    }
    if rechte.is_empty() || !rechte.len().is_multiple_of(2) {
        return None;
    }
    let mut m = 0u32;
    for paar in rechte.as_bytes().chunks(2) {
        let wert = RECHTE_BUCHSTABEN
            .iter()
            .find(|(n, _)| n.as_bytes() == paar)
            .map(|(_, w)| *w)?;
        m |= wert;
    }
    Some(m)
}

/// The short form of a SID: the alias of SDDL for the SIDs this module names (`SY`, `BA`, `BU`, `OW`, `CO`, `AC`), otherwise
/// the text in upper case.
#[must_use]
pub(crate) fn sid_kurz(sid: &str) -> String {
    let gross = sid.to_ascii_uppercase();
    match gross.as_str() {
        "S-1-5-18" => "SY".to_owned(),
        "S-1-5-32-544" => "BA".to_owned(),
        "S-1-5-32-545" => "BU".to_owned(),
        "S-1-3-4" => "OW".to_owned(),
        "S-1-3-0" => "CO".to_owned(),
        "S-1-15-2-1" => "AC".to_owned(),
        _ => gross,
    }
}

/// `text` in pairs of letters, sorted; `None` for an odd length or a character that is no ASCII.
fn paare(text: &str) -> Option<Vec<String>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let mut v: Vec<String> = text
        .as_bytes()
        .chunks(2)
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect();
    v.sort();
    Some(v)
}

/// One entry from the text between its brackets: exactly six fields, no object GUID, a known mask.
fn ace(roh: &str) -> Option<Ace> {
    let f: Vec<&str> = roh.split(';').collect();
    let [art, schalter, rechte, objekt, erbe, sid] = f.as_slice() else {
        return None;
    };
    if art.is_empty() || !objekt.is_empty() || !erbe.is_empty() || sid.is_empty() {
        return None;
    }
    Some(Ace {
        art: (*art).to_owned(),
        schalter: paare(schalter)?,
        maske: maske(rechte)?,
        sid: sid_kurz(sid),
    })
}

/// The flags of a DACL: `P`, `AI`, `AR` in any order, sorted; `None` for another text.
fn listenschalter(mut text: &str) -> Option<Vec<String>> {
    let mut v = Vec::new();
    while !text.is_empty() {
        let n = ["AI", "AR", "P"]
            .into_iter()
            .find(|s| text.starts_with(s))?;
        v.push(n.to_owned());
        text = &text[n.len()..];
    }
    v.sort();
    Some(v)
}

/// The end of the value of `O:` or `G:` in `rest`: the next `G:`, `D:` or `S:`, or the end.
fn wert_ende(rest: &str) -> usize {
    rest.as_bytes()
        .windows(2)
        .position(|w| matches!(w[0], b'G' | b'D' | b'S') && w[1] == b':')
        .unwrap_or(rest.len())
}

/// Reads a descriptor in SDDL as the system writes it (owner, group, DACL; a SACL ends the reading). `None` for every other
/// form, also for an entry with brackets inside (a conditional entry) or with an object GUID, and for a text without a DACL.
#[must_use]
pub(crate) fn sddl_lesen(text: &str) -> Option<Sd> {
    let mut sd = Sd {
        besitzer: None,
        gruppe: None,
        schalter: Vec::new(),
        aces: Vec::new(),
    };
    let mut dacl = false;
    let mut rest = text;
    while !rest.is_empty() {
        let (kopf, danach) = rest.split_at_checked(2)?;
        match kopf {
            "O:" | "G:" => {
                let ende = wert_ende(danach);
                if ende == 0 {
                    return None;
                }
                let wert = Some(sid_kurz(&danach[..ende]));
                if kopf == "O:" {
                    sd.besitzer = wert;
                } else {
                    sd.gruppe = wert;
                }
                rest = &danach[ende..];
            }
            "D:" => {
                let klammer = danach.find('(').unwrap_or(danach.len());
                let ende = danach.find("S:").map_or(klammer, |s| s.min(klammer));
                sd.schalter = listenschalter(&danach[..ende])?;
                let mut r = &danach[ende..];
                while let Some(innen) = r.strip_prefix('(') {
                    let zu = innen.find(')')?;
                    let roh = &innen[..zu];
                    if roh.contains('(') {
                        return None;
                    }
                    sd.aces.push(ace(roh)?);
                    r = &innen[zu + 1..];
                }
                dacl = true;
                rest = r;
            }
            "S:" => break,
            _ => return None,
        }
    }
    dacl.then_some(sd)
}

/// The owners every entry below the product folder may have: `SYSTEM` and the administrators.
const BESITZER_ORDNER: [&str; 2] = ["SY", "BA"];
/// The owner of the product folder itself, as [`ORDNER_RECHTE`] gives it: the administrators.
const BESITZER_WURZEL: &str = "BA";
/// The group of the product folder itself, as [`ORDNER_RECHTE`] gives it: `SYSTEM`.
const GRUPPE_WURZEL: &str = "SY";
/// `NT SERVICE\TrustedInstaller`.
const TRUSTED_INSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
/// The rights on a folder on the way that would let its holder move or replace the product folder later: `DELETE`,
/// `WRITE_DAC`, `WRITE_OWNER`, `FILE_DELETE_CHILD`, `GENERIC_ALL`: the bits `0x0001_0000`, `0x0004_0000`, `0x0008_0000`,
/// `0x40` and `0x1000_0000` in one number (a test names each bit).
pub(crate) const GEFAEHRLICH: u32 = 0x100D_0040;

/// The entries of the descriptor `text`; a text that cannot be read or has no entry is the error `liste` (fail closed, never an
/// empty list that any protected DACL without entries would match).
fn soll_aus(text: &str) -> Result<Vec<Ace>, &'static str> {
    match sddl_lesen(text) {
        Some(s) if !s.aces.is_empty() => Ok(s.aces),
        _ => Err("liste"),
    }
}

/// The entries of [`ORDNER_RECHTE`] ([`soll_aus`]).
fn soll() -> Result<Vec<Ace>, &'static str> {
    soll_aus(ORDNER_RECHTE)
}

/// The flags of a DACL without `AI`, which the system sets itself.
fn ohne_ai(schalter: &[String]) -> Vec<&str> {
    schalter
        .iter()
        .map(String::as_str)
        .filter(|s| *s != "AI")
        .collect()
}

/// The entries `aces` sorted, for a comparison without regard to their order (Windows may put them in its canonical order).
fn sortiert(mut aces: Vec<Ace>) -> Vec<Ace> {
    aces.sort();
    aces
}

/// The check of the product folder itself, exactly [`ORDNER_RECHTE`]: owner `BA`, group `SY`, the DACL protected (flags apart
/// from `AI` exactly `P`), and the same entries (type, flags, mask, SID), in any order and none inherited. The error is the word
/// of the cause: `besitzer`, `gruppe` or `liste`.
///
/// # Errors
/// `besitzer` for another owner or none, `gruppe` for another group or none, `liste` for a text that cannot be read or another
/// DACL.
pub(crate) fn wurzel_pruefen(sddl: &str) -> Result<(), &'static str> {
    let sd = sddl_lesen(sddl).ok_or("liste")?;
    if sd.besitzer.as_deref() != Some(BESITZER_WURZEL) {
        return Err("besitzer");
    }
    if sd.gruppe.as_deref() != Some(GRUPPE_WURZEL) {
        return Err("gruppe");
    }
    if ohne_ai(&sd.schalter) != ["P"] || sortiert(sd.aces) != sortiert(soll()?) {
        return Err("liste");
    }
    Ok(())
}

/// The check of an entry below the product folder: owner `SY` or `BA`, the DACL not protected (flags apart from `AI` none),
/// every entry inherited (`ID`), and without `ID` the entries of [`ORDNER_RECHTE`] as a folder (`ordner`, flags `OI` and `CI`)
/// or a file (no flag) inherits them, in any order.
///
/// # Errors
/// As [`wurzel_pruefen`].
pub(crate) fn kind_pruefen(sddl: &str, ordner: bool) -> Result<(), &'static str> {
    let sd = besitzer_pruefen(sddl)?;
    if !ohne_ai(&sd.schalter).is_empty()
        || !sd.aces.iter().all(|a| a.schalter.iter().any(|s| s == "ID"))
    {
        return Err("liste");
    }
    let ist: Vec<Ace> = sd
        .aces
        .into_iter()
        .map(|mut a| {
            a.schalter.retain(|s| s != "ID");
            a
        })
        .collect();
    let erwartet: Vec<Ace> = soll()?
        .into_iter()
        .map(|mut a| {
            if !ordner {
                a.schalter.clear();
            }
            a
        })
        .collect();
    if sortiert(ist) == sortiert(erwartet) {
        Ok(())
    } else {
        Err("liste")
    }
}

/// The owner of an entry below the product folder: `SY` or `BA`. Returns the read descriptor.
///
/// # Errors
/// `liste` for a text that cannot be read, `besitzer` for another owner or none.
pub(crate) fn besitzer_pruefen(sddl: &str) -> Result<Sd, &'static str> {
    let sd = sddl_lesen(sddl).ok_or("liste")?;
    if sd
        .besitzer
        .as_deref()
        .is_some_and(|b| BESITZER_ORDNER.contains(&b))
    {
        Ok(sd)
    } else {
        Err("besitzer")
    }
}

/// The DACL in SDDL that `--angleichen` sets on an entry below the product folder: `AI`, not protected, exactly the entries of
/// [`ORDNER_RECHTE`] as inherited ones (`ID`), for a folder (`ordner`) with their flags `OI` and `CI`, for a file without them.
/// It is the list a new entry gets from the folder, so [`kind_pruefen`] accepts it; no owner, the owner stays.
///
/// # Errors
/// `liste` for an empty or unreadable [`ORDNER_RECHTE`] ([`soll`]).
pub(crate) fn kind_sddl(ordner: bool) -> Result<String, &'static str> {
    let mut text = String::from("D:AI");
    for a in soll()? {
        let schalter = if ordner {
            a.schalter.concat()
        } else {
            String::new()
        };
        let _ = write!(text, "({};{schalter}ID;0x{:x};;;{})", a.art, a.maske, a.sid);
    }
    Ok(text)
}

/// Whether `sid` (short form) may hold a right of [`GEFAEHRLICH`] on a folder on the way: `SYSTEM`, the administrators,
/// `TrustedInstaller` and OWNER RIGHTS (the owner is checked itself).
fn sid_vertraut(sid: &str) -> bool {
    matches!(sid, "SY" | "BA" | "OW") || sid == TRUSTED_INSTALLER
}

/// The check of a folder on the way from the drive to the product folder (the drive itself included): owner `SY`, `BA` or
/// `TrustedInstaller`, and no entry that applies to the folder itself (no `IO`) and is no denial gives a right of
/// [`GEFAEHRLICH`] to any other SID. Whoever could delete, rename or change the list of such a folder could move the product
/// folder away later and put another one at its path.
///
/// # Errors
/// `eltern_besitzer` for another owner or none, `eltern_liste` for a text that cannot be read or such an entry.
pub(crate) fn eltern_pruefen(sddl: &str) -> Result<(), &'static str> {
    let sd = sddl_lesen(sddl).ok_or("eltern_liste")?;
    if !sd
        .besitzer
        .as_deref()
        .is_some_and(|b| b == "SY" || b == "BA" || b == TRUSTED_INSTALLER)
    {
        return Err("eltern_besitzer");
    }
    let offen = sd.aces.iter().any(|a| {
        a.art != "D"
            && !a.schalter.iter().any(|s| s == "IO")
            && a.maske & GEFAEHRLICH != 0
            && !sid_vertraut(&a.sid)
    });
    if offen { Err("eltern_liste") } else { Ok(()) }
}

// ---- the manifest ---------------------------------------------------------------------------------------------------------

/// The reserved names of Windows that no step of a path of the manifest may begin with.
const RESERVIERT: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Whether `pfad` is a path of the manifest under Windows (package contract, section "Manifest"): at most
/// [`PFAD_HOECHSTENS`] characters, steps separated by `/`, each of `[a-z0-9._-]`, none `.` or `..`, none ending with `.`, none
/// beginning with a reserved name (with or without an ending), and not the manifest itself.
#[must_use]
pub(crate) fn pfad_gut(pfad: &str) -> bool {
    pfad.len() <= PFAD_HOECHSTENS
        && pfad != MANIFEST
        && pfad.split('/').all(|s| {
            !s.is_empty()
                && !s.ends_with('.')
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
                && !RESERVIERT.contains(&s.split('.').next().unwrap_or(s))
        })
}

/// The files of a manifest: path -> (size, sha256).
pub(crate) type Dateien = BTreeMap<String, (u64, [u8; 32])>;

/// 64 hex digits in lower case as 32 bytes; `None` for every other text.
#[must_use]
pub(crate) fn hex_lesen(text: &str) -> Option<[u8; 32]> {
    let b = text.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let ziffer = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let mut aus = [0u8; 32];
    for (i, z) in aus.iter_mut().enumerate() {
        *z = ziffer(b[2 * i])? * 16 + ziffer(b[2 * i + 1])?;
    }
    Some(aus)
}

/// The files of the manifest `roh` of the product folder. The manifest is a JSON object with `plattform` `windows-x64` and a
/// list `dateien` of 1 to [`DATEIEN_HOECHSTENS`] objects, each with exactly the keys `pfad` ([`pfad_gut`]), `groesse` (0 to
/// [`GROESSE_HOECHSTENS`]), `sha256` (64 hex digits in lower case) and `art` (`programm`, `dienst`, `daten`, `lizenz`). No path
/// twice, and no path is a folder of another path. The other fields of the manifest are the contract of the build, not of
/// this check.
///
/// # Errors
/// `()` for every other text.
pub(crate) fn manifest_lesen(roh: &[u8]) -> Result<Dateien, ()> {
    use serde_json::Value;
    if !u64::try_from(roh.len()).is_ok_and(|n| n <= MANIFEST_HOECHSTENS) {
        return Err(());
    }
    let wert: Value = serde_json::from_slice(roh).map_err(|_| ())?;
    if wert.get("plattform").and_then(Value::as_str) != Some("windows-x64") {
        return Err(());
    }
    let liste = wert.get("dateien").and_then(Value::as_array).ok_or(())?;
    if liste.is_empty() || liste.len() > DATEIEN_HOECHSTENS {
        return Err(());
    }
    let mut dateien = Dateien::new();
    for d in liste {
        let o = d.as_object().ok_or(())?;
        if o.len() != 4 {
            return Err(());
        }
        let pfad = o.get("pfad").and_then(Value::as_str).ok_or(())?;
        let groesse = o.get("groesse").and_then(Value::as_u64).ok_or(())?;
        let sha = o
            .get("sha256")
            .and_then(Value::as_str)
            .and_then(hex_lesen)
            .ok_or(())?;
        let art = o.get("art").and_then(Value::as_str).ok_or(())?;
        if !pfad_gut(pfad)
            || groesse > GROESSE_HOECHSTENS
            || !["programm", "dienst", "daten", "lizenz"].contains(&art)
            || dateien.insert(pfad.to_owned(), (groesse, sha)).is_some()
        {
            return Err(());
        }
    }
    if ordner_von(&dateien).iter().any(|o| dateien.contains_key(o)) {
        return Err(());
    }
    Ok(dateien)
}

/// The folders the files of `dateien` need: every proper prefix of a path up to a `/`.
#[must_use]
pub(crate) fn ordner_von(dateien: &Dateien) -> BTreeSet<String> {
    let mut aus = BTreeSet::new();
    for p in dateien.keys() {
        for (i, c) in p.char_indices() {
            if c == '/' {
                aus.insert(p[..i].to_owned());
            }
        }
    }
    aus
}

// ---- SHA-256 --------------------------------------------------------------------------------------------------------------

#[allow(
    clippy::unreadable_literal,
    reason = "the constants are printed as in FIPS 180-4"
)]
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[allow(
    clippy::unreadable_literal,
    reason = "the constants are printed as in FIPS 180-4"
)]
const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Mixes one block of 64 bytes into the state.
#[allow(clippy::many_single_char_names, reason = "the names of FIPS 180-4")]
fn block(zustand: &mut [u32; 8], bytes: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (wort, vier) in w.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *wort = u32::from_be_bytes(*vier);
    }
    for t in 16..64 {
        let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
        let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
        w[t] = w[t - 16]
            .wrapping_add(s0)
            .wrapping_add(w[t - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *zustand;
    for (kt, wt) in K.iter().zip(w) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = g ^ (e & (f ^ g));
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(*kt)
            .wrapping_add(wt);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = a ^ ((a ^ b) & (a ^ c));
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    for (z, neu) in zustand.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *z = z.wrapping_add(neu);
    }
}

/// SHA-256 after FIPS 180-4 over data that come in pieces (the system part reads a file in blocks). A small own implementation,
/// the one of `crates/formate` with a running state: the program imports nothing beyond the `KnownDLLs`, and `bcrypt.dll` is
/// not among them.
#[derive(Debug, Clone)]
pub(crate) struct Sha256 {
    zustand: [u32; 8],
    rest: Vec<u8>,
    laenge: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self {
            zustand: H0,
            rest: Vec::with_capacity(64),
            laenge: 0,
        }
    }
}

impl Sha256 {
    /// Takes the next bytes.
    pub(crate) fn dazu(&mut self, daten: &[u8]) {
        self.laenge = self
            .laenge
            .wrapping_add(u64::try_from(daten.len()).unwrap_or(u64::MAX));
        self.rest.extend_from_slice(daten);
        let (bloecke, _) = self.rest.as_chunks::<64>();
        for b in bloecke {
            block(&mut self.zustand, b);
        }
        let fertig = bloecke.len() * 64;
        self.rest.drain(..fertig);
    }

    /// The digest.
    #[must_use]
    pub(crate) fn ende(mut self) -> [u8; 32] {
        let bits = self.laenge.wrapping_mul(8);
        let mut ende = std::mem::take(&mut self.rest);
        let n = ende.len();
        ende.push(0x80);
        ende.resize(n + 1 + (119 - n) % 64, 0);
        ende.extend_from_slice(&bits.to_be_bytes());
        for b in ende.as_chunks::<64>().0 {
            block(&mut self.zustand, b);
        }
        let mut aus = [0u8; 32];
        for (vier, wort) in aus.as_chunks_mut::<4>().0.iter_mut().zip(self.zustand) {
            *vier = wort.to_be_bytes();
        }
        aus
    }
}

// ---- the listing of a folder ----------------------------------------------------------------------------------------------

/// The offset of `FileAttributes` in a record `FILE_FULL_DIR_INFO`.
const ATTRIBUTE_AB: usize = 56;
/// The offset of `FileNameLength` (in bytes).
const NAMENSLAENGE_AB: usize = 60;
/// The offset of `FileName` (UTF-16 without NUL).
const NAME_AB: usize = 68;

fn u32_bei(puffer: &[u8], ab: usize) -> Option<u32> {
    let bytes = puffer.get(ab..ab.checked_add(4)?)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// The names and attributes of one buffer of `GetFileInformationByHandleEx` with `FileFullDirectoryInfo`: a chain of records,
/// each with `NextEntryOffset` (0 for the last), `FileAttributes`, `FileNameLength` and the name in UTF-16. `.` and `..` are
/// left out. A record that leaves the buffer, an offset that does not move past the fixed part, and a name of an odd length
/// make the whole buffer invalid (`None`). The same reading as `einrichten::verzeichnis_lesen`, here without the library of
/// the crate, so that the program links nothing of the service.
#[must_use]
pub(crate) fn verzeichnis_lesen(puffer: &[u8]) -> Option<Vec<(Vec<u16>, u32)>> {
    let mut namen = Vec::new();
    let mut ab = 0_usize;
    let punkt = u16::from(b'.');
    loop {
        let weiter = usize::try_from(u32_bei(puffer, ab)?).ok()?;
        let attribute = u32_bei(puffer, ab.checked_add(ATTRIBUTE_AB)?)?;
        let laenge = usize::try_from(u32_bei(puffer, ab.checked_add(NAMENSLAENGE_AB)?)?).ok()?;
        let von = ab.checked_add(NAME_AB)?;
        let roh = puffer.get(von..von.checked_add(laenge)?)?;
        let (paare, rest) = roh.as_chunks::<2>();
        if !rest.is_empty() {
            return None;
        }
        let name: Vec<u16> = paare.iter().map(|c| u16::from_le_bytes(*c)).collect();
        if name != [punkt] && name != [punkt, punkt] {
            namen.push((name, attribute));
        }
        if weiter == 0 {
            return Some(namen);
        }
        if weiter < NAME_AB {
            return None;
        }
        ab = ab.checked_add(weiter)?;
    }
}

// ---- the system part and the course of the modes --------------------------------------------------------------------------

/// What the system part reads at an open handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Info {
    /// The attributes (`FILE_ATTRIBUTE_*`).
    pub attribute: u32,
    /// The size in bytes (0 for a folder).
    pub groesse: u64,
    /// The number of names of the entry (hard links).
    pub verweise: u32,
}

/// The system part. Every open is relative to an open handle of a folder and never follows a reparse point; the error is the
/// Win32 code ([`FEHLT_DATEI`], [`FEHLT_WEG`] and [`BESTEHT_ZAHL`] for a missing or an existing entry).
pub(crate) trait System {
    /// An open entry, held until it drops.
    type Griff;
    /// The root of the drive `laufwerk` (`b'C'`).
    fn laufwerk(&mut self, laufwerk: u8) -> Result<Self::Griff, u32>;
    /// The entry `name` of the open folder `ordner`, sharing reading and writing (never deletion): for the folders.
    fn oeffnen(&mut self, ordner: &Self::Griff, name: &str) -> Result<Self::Griff, u32>;
    /// The file `name` of the open folder `ordner`, sharing only reading: the open fails while another handle may write it, and
    /// no handle may write it while this one is held, so the data read and hashed are the data that stay.
    fn oeffnen_datei(&mut self, ordner: &Self::Griff, name: &str) -> Result<Self::Griff, u32>;
    /// A new folder `name` in the open folder `ordner` with the descriptor `sddl` given at its creation; never an existing one.
    fn anlegen(&mut self, ordner: &Self::Griff, name: &str, sddl: &str)
    -> Result<Self::Griff, u32>;
    /// Attributes, size and number of names.
    fn info(&mut self, griff: &Self::Griff) -> Result<Info, u32>;
    /// Names (UTF-16) and attributes of the entries of an open folder, without `.` and `..`.
    fn eintraege(&mut self, griff: &Self::Griff) -> Result<Vec<(Vec<u16>, u32)>, u32>;
    /// Owner and DACL as SDDL.
    fn sddl(&mut self, griff: &Self::Griff) -> Result<String, u32>;
    /// The data of an open file, at most `hoechstens + 1` bytes.
    fn lesen(&mut self, griff: &Self::Griff, hoechstens: u64) -> Result<Vec<u8>, u32>;
    /// The SHA-256 of the data of an open file.
    fn hash(&mut self, griff: &Self::Griff) -> Result<[u8; 32], u32>;
    /// Deletes the empty folder `name` of the open folder `ordner`, without following a reparse point.
    fn loeschen(&mut self, ordner: &Self::Griff, name: &str) -> Result<(), u32>;
    /// Deletes the empty folder of the handle `griff` from [`System::anlegen`] over that handle (`FILE_DISPOSITION_INFO`), no path.
    fn verwerfen(&mut self, griff: Self::Griff) -> Result<(), u32>;
    /// The entry `name` of the open folder `ordner`, opened to change its descriptor (`WRITE_DAC`, `WRITE_OWNER`, the descriptor
    /// and the attributes, for a folder (`ist_ordner`) also its listing), sharing reading and writing (never deletion), never
    /// following a reparse point. A file is opened without access to its data, so an open of another never stops it.
    fn oeffnen_setzen(
        &mut self,
        ordner: &Self::Griff,
        name: &str,
        ist_ordner: bool,
    ) -> Result<Self::Griff, u32>;
    /// Sets the descriptor `sddl` on the open entry `griff`, over the handle (no path, no walk of the system below it): with
    /// `wurzel` owner, group and a protected DACL, otherwise only the DACL, not protected.
    fn setzen(&mut self, griff: &Self::Griff, sddl: &str, wurzel: bool) -> Result<(), u32>;
}

/// The handles from the drive down to the parent of the product folder, each checked by [`eltern_pruefen`], not a reparse
/// point and a folder. A missing folder on the way is `eltern_fehlt`: the program never makes a parent (it would get no list).
fn weg<S: System>(sys: &mut S, ziel: &Ziel) -> Result<Vec<S::Griff>, Fehler> {
    let mut griffe = vec![
        sys.laufwerk(ziel.laufwerk)
            .map_err(|c| Fehler::system("laufwerk", c))?,
    ];
    let eltern = &ziel.stufen[..ziel.stufen.len() - 1];
    for i in 0..=eltern.len() {
        let g = griffe.last().ok_or_else(|| Fehler::system("weg", 0))?;
        let info = sys.info(g).map_err(|c| Fehler::system("info", c))?;
        let sddl = sys.sddl(g).map_err(|c| Fehler::system("sddl", c))?;
        let ort = |schritt| Fehler {
            code: ORT,
            schritt,
            zahl: u32::try_from(i).unwrap_or(u32::MAX),
            pfad: None,
        };
        if info.attribute & ATTR_UMLENKUNG != 0 {
            return Err(ort("eltern_umgelenkt"));
        }
        if info.attribute & ATTR_ORDNER == 0 {
            return Err(ort("eltern_art"));
        }
        eltern_pruefen(&sddl).map_err(ort)?;
        let Some(name) = eltern.get(i) else {
            break;
        };
        let neu = sys.oeffnen(g, name).map_err(|c| match c {
            FEHLT_DATEI | FEHLT_WEG => Fehler {
                code: ORT,
                schritt: "eltern_fehlt",
                zahl: c,
                pfad: None,
            },
            c => Fehler::system("oeffnen", c),
        })?;
        griffe.push(neu);
    }
    Ok(griffe)
}

/// The last step of the path of the product folder.
fn name(ziel: &Ziel) -> &str {
    ziel.stufen.last().map_or("", String::as_str)
}

/// `--anlegen`: the folders on the way ([`weg`]), then the product folder relative to its parent with [`ORDNER_RECHTE`] at its
/// creation, read back: no reparse point, a folder, [`wurzel_pruefen`]. A folder this call made and that fails the read-back goes
/// again over its held handle, without a path, before the error returns ([`System::verwerfen`]). After the read-back no error
/// path remains (the handles only close). The rollback `--zurueck` stands after `--anlegen` in the sequence and is in the
/// rollback script only once `--anlegen` succeeded, so it never meets a folder this call did not make.
///
/// # Errors
/// [`BESTEHT`] for an existing product folder; [`ORT`] for a deviation; [`SYSTEMAUFRUF`] for a failed call.
pub(crate) fn anlegen<S: System>(sys: &mut S, ziel: &Ziel) -> Result<(), Fehler> {
    let weg = weg(sys, ziel)?;
    let eltern = weg.last().ok_or_else(|| Fehler::system("weg", 0))?;
    let g = sys
        .anlegen(eltern, name(ziel), ORDNER_RECHTE)
        .map_err(|c| match c {
            BESTEHT_ZAHL => Fehler {
                code: BESTEHT,
                schritt: "besteht",
                zahl: c,
                pfad: Some(String::new()),
            },
            c => Fehler::system("anlegen", c),
        })?;
    match wurzel_ansehen(sys, &g) {
        Ok(()) => Ok(()),
        Err(f) => {
            // the own new folder, empty, goes over the held handle (no path); an error of this removal does not hide the first
            // error. After a success no step of this mode can fail any more: the handle only closes.
            let _ = sys.verwerfen(g);
            Err(f)
        }
    }
}

/// The product folder itself: no reparse point, a folder, [`wurzel_pruefen`].
fn wurzel_ansehen<S: System>(sys: &mut S, g: &S::Griff) -> Result<(), Fehler> {
    let info = sys.info(g).map_err(|c| Fehler::system("info", c))?;
    if info.attribute & ATTR_UMLENKUNG != 0 {
        return Err(Fehler::ort("umgelenkt", ""));
    }
    if info.attribute & ATTR_ORDNER == 0 {
        return Err(Fehler::ort("art", ""));
    }
    let sddl = sys.sddl(g).map_err(|c| Fehler::system("sddl", c))?;
    wurzel_pruefen(&sddl).map_err(|s| Fehler::ort(s, ""))
}

/// Opens the product folder below its parent; a missing one is `fehlt`.
fn wurzel_oeffnen<S: System>(
    sys: &mut S,
    ziel: &Ziel,
) -> Result<(Vec<S::Griff>, S::Griff), Fehler> {
    let weg = weg(sys, ziel)?;
    let eltern = weg.last().ok_or_else(|| Fehler::system("weg", 0))?;
    let g = sys.oeffnen(eltern, name(ziel)).map_err(oeffnen_fehler)?;
    Ok((weg, g))
}

/// The error of a failed open of the product folder: a missing one is `fehlt`, every other `oeffnen`.
fn oeffnen_fehler(c: u32) -> Fehler {
    match c {
        FEHLT_DATEI | FEHLT_WEG => Fehler {
            code: ORT,
            schritt: "fehlt",
            zahl: c,
            pfad: Some(String::new()),
        },
        c => Fehler::system("oeffnen", c),
    }
}

/// The state of a walk of `--pruefen`.
struct Gang<'a> {
    dateien: &'a Dateien,
    ordner: BTreeSet<String>,
    gesehen: BTreeSet<String>,
    zahl: usize,
}

/// One entry below the product folder, opened: no reparse point at the handle and the kind `ordner`.
fn art_ansehen<S: System>(
    sys: &mut S,
    g: &S::Griff,
    rel: &str,
    ordner: bool,
) -> Result<Info, Fehler> {
    let info = sys.info(g).map_err(|c| Fehler::system("info", c))?;
    if info.attribute & ATTR_UMLENKUNG != 0 {
        return Err(Fehler::ort("umgelenkt", rel));
    }
    if (info.attribute & ATTR_ORDNER != 0) != ordner {
        return Err(Fehler::ort("art", rel));
    }
    Ok(info)
}

/// One entry below the product folder, opened: [`art_ansehen`], then [`kind_pruefen`].
fn kind_ansehen<S: System>(
    sys: &mut S,
    g: &S::Griff,
    rel: &str,
    ordner: bool,
) -> Result<Info, Fehler> {
    let info = art_ansehen(sys, g, rel, ordner)?;
    let sddl = sys.sddl(g).map_err(|c| Fehler::system("sddl", c))?;
    kind_pruefen(&sddl, ordner).map_err(|s| Fehler::ort(s, rel))?;
    Ok(info)
}

/// Reads the folder `g` at the relative path `praefix` (`""` or ending with `/`) at the depth `tiefe`, and everything below it.
fn gehen<S: System>(
    sys: &mut S,
    gang: &mut Gang<'_>,
    g: &S::Griff,
    praefix: &str,
    tiefe: usize,
) -> Result<(), Fehler> {
    let liste = sys.eintraege(g).map_err(|c| Fehler::system("liste", c))?;
    for (roh, attribute) in liste {
        gang.zahl += 1;
        if gang.zahl > EINTRAEGE_HOECHSTENS {
            return Err(Fehler::ort("zu_viele", praefix));
        }
        let Ok(name) = String::from_utf16(&roh) else {
            let rel = format!("{praefix}{}", String::from_utf16_lossy(&roh));
            return Err(Fehler::ort("zusatz", &rel));
        };
        let rel = format!("{praefix}{name}");
        if !stufe_gut(&name) {
            return Err(Fehler::ort("zusatz", &rel));
        }
        if attribute & ATTR_UMLENKUNG != 0 {
            return Err(Fehler::ort("umgelenkt", &rel));
        }
        let ordner = attribute & ATTR_ORDNER != 0;
        if rel == MANIFEST && !ordner {
            continue;
        }
        let bekannt = if ordner {
            gang.ordner.contains(&rel)
        } else {
            gang.dateien.contains_key(&rel)
        };
        if !bekannt {
            return Err(Fehler::ort("zusatz", &rel));
        }
        let k = if ordner {
            sys.oeffnen(g, &name)
        } else {
            sys.oeffnen_datei(g, &name)
        }
        .map_err(|c| Fehler::system("oeffnen", c))?;
        let info = kind_ansehen(sys, &k, &rel, ordner)?;
        if ordner {
            if tiefe + 1 >= TIEFE_HOECHSTENS {
                return Err(Fehler::ort("zu_viele", &rel));
            }
            gehen(sys, gang, &k, &format!("{rel}/"), tiefe + 1)?;
            continue;
        }
        if info.verweise != 1 {
            return Err(Fehler::ort("verweis", &rel));
        }
        let (groesse, sha) = gang.dateien.get(&rel).copied().unwrap_or((0, [0; 32]));
        if info.groesse != groesse {
            return Err(Fehler::ort("hash", &rel));
        }
        if sys.hash(&k).map_err(|c| Fehler::system("hash", c))? != sha {
            return Err(Fehler::ort("hash", &rel));
        }
        gang.gesehen.insert(rel);
    }
    Ok(())
}

/// `--pruefen`: the folders on the way ([`weg`]), the product folder ([`wurzel_pruefen`]), `manifest.json` (a file with one
/// name and an inherited list, at most [`MANIFEST_HOECHSTENS`] bytes, [`manifest_lesen`]), then every entry below the folder:
/// no reparse point, only the folders the manifest needs and the files it names, each with an inherited list and owner `SY`
/// or `BA` ([`kind_pruefen`]), a file with one name, its size and its sha256; every file of the manifest is there.
///
/// # Errors
/// [`ORT`] for a deviation, with the path relative to the folder; [`SYSTEMAUFRUF`] for a failed call.
pub(crate) fn pruefen<S: System>(sys: &mut S, ziel: &Ziel) -> Result<(), Fehler> {
    let (_weg, w) = wurzel_oeffnen(sys, ziel)?;
    wurzel_ansehen(sys, &w)?;
    let (_, dateien) = manifest_von(sys, &w, true)?;
    let mut gang = Gang {
        ordner: ordner_von(&dateien),
        dateien: &dateien,
        gesehen: BTreeSet::new(),
        zahl: 0,
    };
    gehen(sys, &mut gang, &w, "", 0)?;
    if let Some(p) = dateien.keys().find(|p| !gang.gesehen.contains(*p)) {
        return Err(Fehler::ort("fehlt", p));
    }
    Ok(())
}

/// The data and the files of `manifest.json` of the open product folder `w`: a file with one name, no reparse point, with
/// `liste` also an inherited list ([`kind_ansehen`], otherwise [`art_ansehen`]: before `--angleichen` sets the lists the file
/// still has the list of the older version), at most [`MANIFEST_HOECHSTENS`] bytes, [`manifest_lesen`].
fn manifest_von<S: System>(
    sys: &mut S,
    w: &S::Griff,
    liste: bool,
) -> Result<(Vec<u8>, Dateien), Fehler> {
    let m = sys.oeffnen_datei(w, MANIFEST).map_err(|c| match c {
        FEHLT_DATEI | FEHLT_WEG => Fehler::ort("fehlt", MANIFEST),
        c => Fehler::system("oeffnen", c),
    })?;
    let info = if liste {
        kind_ansehen(sys, &m, MANIFEST, false)?
    } else {
        art_ansehen(sys, &m, MANIFEST, false)?
    };
    if info.verweise != 1 {
        return Err(Fehler::ort("verweis", MANIFEST));
    }
    if info.groesse > MANIFEST_HOECHSTENS {
        return Err(Fehler::ort("manifest", MANIFEST));
    }
    let roh = sys
        .lesen(&m, MANIFEST_HOECHSTENS)
        .map_err(|c| Fehler::system("lesen", c))?;
    let dateien = manifest_lesen(&roh).map_err(|()| Fehler::ort("manifest", MANIFEST))?;
    Ok((roh, dateien))
}

/// One file `rel` of the manifest below the open product folder `w`, opened step by step relative to the handle before
/// (folders over [`System::oeffnen`], the file over [`System::oeffnen_datei`], sharing only reading): a file with the size
/// `groesse` and the sha256 `sha`; a missing step is `fehlt`. Every step is checked at its open handle: no reparse point
/// (`umgelenkt`, with the path of the step), a folder before the file and a file with one name at the end. A file that cannot be
/// opened, hashed or read ends the call; nothing is skipped.
fn datei_pruefen<S: System>(
    sys: &mut S,
    w: &S::Griff,
    rel: &str,
    groesse: u64,
    sha: &[u8; 32],
) -> Result<(), Fehler> {
    let fehlt = |c| match c {
        FEHLT_DATEI | FEHLT_WEG => Fehler::ort("fehlt", rel),
        c => Fehler::system("oeffnen", c),
    };
    let teile: Vec<&str> = rel.split('/').collect();
    let (datei, ordner) = teile
        .split_last()
        .ok_or_else(|| Fehler::ort("manifest", rel))?;
    let mut griffe: Vec<S::Griff> = Vec::new();
    for (i, t) in ordner.iter().enumerate() {
        let g = sys.oeffnen(griffe.last().unwrap_or(w), t).map_err(fehlt)?;
        art_ansehen(sys, &g, &teile[..=i].join("/"), true)?;
        griffe.push(g);
    }
    let k = sys
        .oeffnen_datei(griffe.last().unwrap_or(w), datei)
        .map_err(fehlt)?;
    let info = art_ansehen(sys, &k, rel, false)?;
    if info.verweise != 1 {
        return Err(Fehler::ort("verweis", rel));
    }
    if info.groesse != groesse || sys.hash(&k).map_err(|c| Fehler::system("hash", c))? != *sha {
        return Err(Fehler::ort("hash", rel));
    }
    Ok(())
}

/// `--zurueck`: the folders on the way ([`weg`]); no product folder is success; a folder that is a reparse point, not a folder,
/// not exactly [`ORDNER_RECHTE`] ([`wurzel_pruefen`]) or not empty stays and ends with [`ORT`]; otherwise it goes.
///
/// # Errors
/// [`ORT`] for a folder that stays; [`SYSTEMAUFRUF`] for a failed call.
pub(crate) fn zurueck<S: System>(sys: &mut S, ziel: &Ziel) -> Result<(), Fehler> {
    let (weg, w) = match wurzel_oeffnen(sys, ziel) {
        Ok(x) => x,
        Err(f) if f.schritt == "fehlt" => return Ok(()),
        Err(f) => return Err(f),
    };
    wurzel_ansehen(sys, &w)?;
    if !sys
        .eintraege(&w)
        .map_err(|c| Fehler::system("liste", c))?
        .is_empty()
    {
        return Err(Fehler::ort("nicht_leer", ""));
    }
    drop(w);
    let eltern = weg.last().ok_or_else(|| Fehler::system("weg", 0))?;
    sys.loeschen(eltern, name(ziel))
        .map_err(|c| Fehler::system("loeschen", c))
}

/// The three walks of `--angleichen` over the tree below the product folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gang3 {
    /// Before any change: every entry is its own object of an allowed owner ([`besitzer_pruefen`]).
    Vorher,
    /// Sets [`kind_sddl`] on every entry, each folder before its entries.
    Setzen,
    /// The check of the result: [`kind_pruefen`] on every entry.
    Nachher,
}

/// One walk of `--angleichen` over the folder `g` at the relative path `praefix` (`""` or ending with `/`) at the depth `tiefe`,
/// and everything below it. For every entry, at its open handle: a good name, no reparse point (in the listing and at the
/// handle), the kind of the listing, a file with exactly one name; then the step of `gang`. A folder is handled before its
/// entries. `zahl` counts the entries of the walk against [`EINTRAEGE_HOECHSTENS`].
fn baum<S: System>(
    sys: &mut S,
    g: &S::Griff,
    praefix: &str,
    tiefe: usize,
    zahl: &mut usize,
    gang: Gang3,
) -> Result<(), Fehler> {
    let liste = sys.eintraege(g).map_err(|c| Fehler::system("liste", c))?;
    for (roh, attribute) in liste {
        *zahl += 1;
        if *zahl > EINTRAEGE_HOECHSTENS {
            return Err(Fehler::ort("zu_viele", praefix));
        }
        let name = String::from_utf16(&roh)
            .ok()
            .filter(|n| stufe_gut(n))
            .ok_or_else(|| {
                Fehler::ort(
                    "name",
                    &format!("{praefix}{}", String::from_utf16_lossy(&roh)),
                )
            })?;
        let rel = format!("{praefix}{name}");
        if attribute & ATTR_UMLENKUNG != 0 {
            return Err(Fehler::ort("umgelenkt", &rel));
        }
        let ordner = attribute & ATTR_ORDNER != 0;
        let k = if gang == Gang3::Setzen {
            sys.oeffnen_setzen(g, &name, ordner)
        } else {
            sys.oeffnen(g, &name)
        }
        .map_err(|c| Fehler::system("oeffnen", c))?;
        let info = sys.info(&k).map_err(|c| Fehler::system("info", c))?;
        if info.attribute & ATTR_UMLENKUNG != 0 {
            return Err(Fehler::ort("umgelenkt", &rel));
        }
        if (info.attribute & ATTR_ORDNER != 0) != ordner {
            return Err(Fehler::ort("art", &rel));
        }
        if !ordner && info.verweise != 1 {
            return Err(Fehler::ort("verweis", &rel));
        }
        match gang {
            Gang3::Setzen => {
                let soll = kind_sddl(ordner).map_err(|s| Fehler::ort(s, &rel))?;
                sys.setzen(&k, &soll, false)
                    .map_err(|c| Fehler::system("setzen", c))?;
            }
            Gang3::Vorher | Gang3::Nachher => {
                let sddl = sys.sddl(&k).map_err(|c| Fehler::system("sddl", c))?;
                if gang == Gang3::Vorher {
                    besitzer_pruefen(&sddl).map_err(|s| Fehler::ort(s, &rel))?;
                } else {
                    kind_pruefen(&sddl, ordner).map_err(|s| Fehler::ort(s, &rel))?;
                }
            }
        }
        if ordner {
            if tiefe + 1 >= TIEFE_HOECHSTENS {
                return Err(Fehler::ort("zu_viele", &rel));
            }
            baum(sys, &k, &format!("{rel}/"), tiefe + 1, zahl, gang)?;
        }
    }
    Ok(())
}

/// `--angleichen`, at an upgrade after `InstallFiles`: the folders on the way ([`weg`]), the product folder opened to change
/// its descriptor (no reparse point, a folder). Then three walks over the whole tree ([`baum`]): first without a change (an
/// entry that is no own object or has another owner stops before anything is set), followed by the content check
/// ([`inhalt_pruefen`]) that only reads, so a changed file stops before anything is set; then [`ORDNER_RECHTE`] on the folder
/// and [`kind_sddl`] on every entry below it, top down, then the check of the folder ([`wurzel_pruefen`]) and of every entry
/// ([`kind_pruefen`]). Last the content again: `manifest.json` has the sha256 `sha` the MSI gives in
/// the call (so its list is the one of the MSI, not one a user wrote under an older version), and every file it names is there
/// with its size and sha256 ([`datei_pruefen`]); this second check closes the gap between the first one and the setting.
/// Below `bin\` and `lib\` only what the manifest names ([`zusatz_pruefen`], after each content check, so also before anything
/// is set). Elsewhere entries the manifest does not name stay allowed when owner and list are right: the files of the older
/// version are still there until the installer removes that version after this action. A tree that already has the lists
/// passes unchanged in its result. alt: entries the manifest does not name stayed allowed below `bin\` and `lib\` as well.
///
/// # Errors
/// [`ORT`] for a deviation, with the path relative to the folder; [`SYSTEMAUFRUF`] for a failed call.
pub(crate) fn angleichen<S: System>(
    sys: &mut S,
    ziel: &Ziel,
    sha: &[u8; 32],
) -> Result<(), Fehler> {
    let weg = weg(sys, ziel)?;
    let eltern = weg.last().ok_or_else(|| Fehler::system("weg", 0))?;
    let w = sys
        .oeffnen_setzen(eltern, name(ziel), true)
        .map_err(oeffnen_fehler)?;
    let info = sys.info(&w).map_err(|c| Fehler::system("info", c))?;
    if info.attribute & ATTR_UMLENKUNG != 0 {
        return Err(Fehler::ort("umgelenkt", ""));
    }
    if info.attribute & ATTR_ORDNER == 0 {
        return Err(Fehler::ort("art", ""));
    }
    baum(sys, &w, "", 0, &mut 0, Gang3::Vorher)?;
    let dateien = inhalt_pruefen(sys, &w, sha)?;
    zusatz_pruefen(sys, &w, &dateien)?;
    sys.setzen(&w, ORDNER_RECHTE, true)
        .map_err(|c| Fehler::system("setzen", c))?;
    baum(sys, &w, "", 0, &mut 0, Gang3::Setzen)?;
    wurzel_ansehen(sys, &w)?;
    baum(sys, &w, "", 0, &mut 0, Gang3::Nachher)?;
    let dateien = inhalt_pruefen(sys, &w, sha)?;
    zusatz_pruefen(sys, &w, &dateien)
}

/// The content of the open product folder `w` against the MSI, only reading: `manifest.json` ([`manifest_von`] without the
/// check of its list: the walks of [`baum`] check the lists) has the sha256 `sha`, then every file it names has its size and
/// sha256 ([`datei_pruefen`]). Returns the files of the manifest.
fn inhalt_pruefen<S: System>(sys: &mut S, w: &S::Griff, sha: &[u8; 32]) -> Result<Dateien, Fehler> {
    let (roh, dateien) = manifest_von(sys, w, false)?;
    let mut h = Sha256::default();
    h.dazu(&roh);
    if h.ende() != *sha {
        return Err(Fehler::ort("hash", MANIFEST));
    }
    for (rel, (groesse, datei_sha)) in &dateien {
        datei_pruefen(sys, w, rel, *groesse, datei_sha)?;
    }
    Ok(dateien)
}

/// The folders below the product folder from which the programs load libraries and scripts (decision of the orchestrator,
/// 18.12.2026, point 3): at `--angleichen` they hold only what the manifest of the MSI names, as at `--pruefen`.
pub(crate) const NUR_MANIFEST: [&str; 2] = ["bin", "lib"];

/// `--angleichen` for the folders of [`NUR_MANIFEST`] (decision of the orchestrator, 18.12.2026, point 3): every entry below
/// them is a folder the manifest `dateien` needs or a file it names; any other entry (a library the package does not know,
/// put there under the older version) is `zusatz` with its path, and the upgrade stops before anything is set, on both ways of
/// replacing the files (`REINSTALLMODE=amus` writes only the files of the MSI and leaves such an entry). Below the other
/// folders an entry the manifest does not name stays allowed: the files of the older version are still there until the
/// installer removes that version after this action. A folder of [`NUR_MANIFEST`] that is missing is no finding here (the
/// content check names a missing file). alt: every entry the manifest does not name stays allowed.
fn zusatz_pruefen<S: System>(sys: &mut S, w: &S::Griff, dateien: &Dateien) -> Result<(), Fehler> {
    let ordner = ordner_von(dateien);
    let mut zahl = 0;
    for oben in NUR_MANIFEST {
        let g = match sys.oeffnen(w, oben) {
            Ok(g) => g,
            Err(FEHLT_DATEI | FEHLT_WEG) => continue,
            Err(c) => return Err(Fehler::system("oeffnen", c)),
        };
        art_ansehen(sys, &g, oben, true)?;
        if !ordner.contains(oben) {
            return Err(Fehler::ort("zusatz", oben));
        }
        nur_bekannt(
            sys,
            &g,
            &format!("{oben}/"),
            1,
            &mut zahl,
            (&ordner, dateien),
        )?;
    }
    Ok(())
}

/// One folder of [`zusatz_pruefen`] at the relative path `praefix` (ending with `/`) and the depth `tiefe`, and everything below
/// it: a good name, no reparse point in the listing, and a folder of `ordner` or a file of `dateien`; a folder is opened and read
/// in turn. `zahl` counts the entries against [`EINTRAEGE_HOECHSTENS`].
fn nur_bekannt<S: System>(
    sys: &mut S,
    g: &S::Griff,
    praefix: &str,
    tiefe: usize,
    zahl: &mut usize,
    (ordner, dateien): (&BTreeSet<String>, &Dateien),
) -> Result<(), Fehler> {
    let liste = sys.eintraege(g).map_err(|c| Fehler::system("liste", c))?;
    for (roh, attribute) in liste {
        *zahl += 1;
        if *zahl > EINTRAEGE_HOECHSTENS {
            return Err(Fehler::ort("zu_viele", praefix));
        }
        let rel = format!("{praefix}{}", String::from_utf16_lossy(&roh));
        let name = String::from_utf16(&roh)
            .ok()
            .filter(|n| stufe_gut(n))
            .ok_or_else(|| Fehler::ort("zusatz", &rel))?;
        if attribute & ATTR_UMLENKUNG != 0 {
            return Err(Fehler::ort("umgelenkt", &rel));
        }
        let ist_ordner = attribute & ATTR_ORDNER != 0;
        let bekannt = if ist_ordner {
            ordner.contains(&rel)
        } else {
            dateien.contains_key(&rel)
        };
        if !bekannt {
            return Err(Fehler::ort("zusatz", &rel));
        }
        if ist_ordner {
            if tiefe + 1 >= TIEFE_HOECHSTENS {
                return Err(Fehler::ort("zu_viele", &rel));
            }
            let k = sys
                .oeffnen(g, &name)
                .map_err(|c| Fehler::system("oeffnen", c))?;
            art_ansehen(sys, &k, &rel, true)?;
            nur_bekannt(
                sys,
                &k,
                &format!("{rel}/"),
                tiefe + 1,
                zahl,
                (ordner, dateien),
            )?;
        }
    }
    Ok(())
}

/// Runs `modus` for `ziel` over the system part.
///
/// # Errors
/// The error of the mode.
pub(crate) fn ausfuehren<S: System>(sys: &mut S, modus: Modus, ziel: &Ziel) -> Result<(), Fehler> {
    match modus {
        Modus::Anlegen => anlegen(sys, ziel),
        Modus::Pruefen => pruefen(sys, ziel),
        Modus::Zurueck => zurueck(sys, ziel),
        Modus::Angleichen(sha) => angleichen(sys, ziel, &sha),
    }
}

/// The program `wb-ordner`: an unknown call is 64 with [`FALSCH_ZEILE`]; outside Windows 69 with `NICHT_WINDOWS_ZEILE`;
/// under Windows the mode over the system part, its line on stderr and its event on an error, and its exit code.
#[must_use]
pub(crate) fn programm(argumente: impl Iterator<Item = OsString>) -> ExitCode {
    let argumente: Vec<OsString> = argumente.collect();
    let Some((modus, ziel)) = aufruf(&argumente) else {
        let _ = writeln!(std::io::stderr(), "{FALSCH_ZEILE}");
        return ExitCode::from(AUFRUF);
    };
    lauf(modus, &ziel)
}

/// Outside Windows: one line, exit code [`NICHT_WINDOWS`].
#[cfg(not(windows))]
fn lauf(_modus: Modus, _ziel: &Ziel) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "{NICHT_WINDOWS_ZEILE}");
    ExitCode::from(NICHT_WINDOWS)
}

// Under Windows the system part runs the mode.
#[cfg(windows)]
use windows::lauf;
