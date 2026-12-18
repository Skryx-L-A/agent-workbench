//! The pure parts of step 3 of contract 1 ("Eigene Konfiguration"), on every system: the form of the own configuration, the
//! limits of the three files of step 3 and step 4a, and the place of these files under Windows. Nothing here opens a file.
//!
//! The Unix reader ([`crate::konfig`]) and the Windows order ([`crate::ablauf_win`]) take the keys and their checks from here;
//! the two differ only in the rule for a path: [`crate::ordner_form`] under Unix, `winpfad::ist_windows_pfad` under Windows.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;

use einstellungen::Einstellungen;
use einstellungen::json::{Wert, lesen};

use crate::fehler::Fehler;

/// The largest configuration file in bytes.
pub const KONFIG_MAX: u64 = 65_536;

/// The largest default of the firm in bytes (the limit of contract 2).
pub const VORGABE_MAX: u64 = 65_536;

/// The largest settings file that is read; a longer one is cut there and stage 1 of contract 2 refuses it.
pub const EINST_LESEN_MAX: u64 = 65_537;

/// The folder of the own files of a person under `%ProgramData%` (decision of the orchestrator, 01.12.2026, F1): below it one
/// folder per person, named by the SID of the person, with `lauf.json`, `vorgabe.json` and the enclosure file. The package or an
/// admin tool writes them, never the agent; the person only reads them. One folder per person, so that no person reads the
/// project roots of another. The package contract fixes who makes the folder of a person.
pub const ORDNER_WINDOWS: &str = r"agent-workbench\lauf";

/// The level of the package under `%ProgramData%` above [`ORDNER_WINDOWS`]. Step 3 checks it before the first file below it
/// (decision of the orchestrator, 01.12.2026: every user of the level wants no reparse point and the owner the administrators or
/// `SYSTEM`, fail closed).
pub const EBENE_WINDOWS: &str = "agent-workbench";

/// The level `<programmdaten>\agent-workbench` ([`EBENE_WINDOWS`]). `None` when it has not the form of a Windows path.
#[must_use]
pub fn ebene_windows(programmdaten: &str) -> Option<String> {
    let ebene = format!("{programmdaten}\\{EBENE_WINDOWS}");
    winpfad::ist_windows_pfad(&ebene).then_some(ebene)
}

/// The name of the own configuration in the folder of the person under Windows.
pub const KONFIG_NAME: &str = "lauf.json";

/// The name of the default of the firm in the folder of the person under Windows.
pub const VORGABE_NAME: &str = "vorgabe.json";

/// The folder of the own files of the person with the SID `sid` under Windows: `<programmdaten>\agent-workbench\lauf\<sid>`.
/// `programmdaten` is `%ProgramData%` as the system names it (`winsys::programmdaten`) and `sid` the text of the own SID
/// (`winsys::eigene_sid`), never a value of the environment. `None` when `sid` has not the text form of a SID (`S-`, then only
/// digits and `-`) or the folder has not the form of a Windows path.
#[must_use]
pub fn ordner_windows(programmdaten: &str, sid: &str) -> Option<String> {
    let rest = sid.strip_prefix("S-")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return None;
    }
    let ordner = format!("{programmdaten}\\{ORDNER_WINDOWS}\\{sid}");
    winpfad::ist_windows_pfad(&ordner).then_some(ordner)
}

/// The file `name` in the folder `ordner` of [`ordner_windows`], with the separator of Windows on every system.
#[must_use]
pub fn datei_windows(ordner: &str, name: &str) -> PathBuf {
    PathBuf::from(format!("{ordner}\\{name}"))
}

/// Reads at most `max` bytes of `quelle`. `None` when reading fails or the source holds more than `max` bytes.
#[must_use]
pub fn begrenzt_lesen(quelle: impl Read, max: u64) -> Option<Vec<u8>> {
    let mut text = Vec::new();
    quelle.take(max + 1).read_to_end(&mut text).ok()?;
    (u64::try_from(text.len()).ok()? <= max).then_some(text)
}

/// The settings file after step 3: the file checked after contract 2 and the bytes it was read from. Step 4b compares the
/// values of the admins on exactly these bytes (`ziele::admin::Bezug::datei`), so the file is opened and read once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeleseneEinstellungen {
    /// The settings file, checked after contract 2.
    pub einst: Einstellungen,
    /// The bytes read in step 3, at most [`EINST_LESEN_MAX`].
    pub bytes: Vec<u8>,
}

/// Step 3, the settings file: reads at most [`EINST_LESEN_MAX`] bytes of the open file and checks them after contract 2.
/// The bytes come back with the file.
///
/// # Errors
/// `lauf.einst_unlesbar` when reading fails; the `einst.*` code of contract 2 otherwise.
pub fn einstellungen_aus(datei: impl Read) -> Result<GeleseneEinstellungen, Fehler> {
    let mut bytes = Vec::new();
    datei
        .take(EINST_LESEN_MAX)
        .read_to_end(&mut bytes)
        .map_err(|_| Fehler::EinstUnlesbar)?;
    let einst = einstellungen::lesen(&bytes).map_err(Fehler::Einst)?;
    Ok(GeleseneEinstellungen { einst, bytes })
}

/// The programs of the session that run outside the enclosure, and the two that run inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programme {
    /// `rangkern` (the search process, contract 4).
    pub rangkern: PathBuf,
    /// The model path (contract 8).
    pub modellweg: PathBuf,
    /// The trampoline `werkbank-lauf-kind`.
    pub kind: PathBuf,
    /// `such-mcp`, the MCP tool inside the enclosure (copilot).
    pub such_mcp: PathBuf,
    /// `einschluss-weiter`, the forwarder inside the enclosure. Under Windows the key is optional and never used (decision of the
    /// orchestrator, 11.12.2026: the Windows package delivers no forwarder); without it the field is the empty path.
    pub weiter: PathBuf,
}

/// The own configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Konfig {
    /// The settings file (contract 2).
    pub einstellungen: PathBuf,
    /// The vault of the search process.
    pub vault: PathBuf,
    /// The log folder.
    pub protokoll: PathBuf,
    /// The folder of `ordnermarken.json` and `ordnermarken.lock`.
    pub zustand: PathBuf,
    /// The folder of the socket folders of the sessions.
    pub laufzeit: PathBuf,
    /// The folder of the session folders (state folder and configuration files of the harness).
    pub sitzungen: PathBuf,
    /// The folder of the conversations (contract 1, "Ablage des Gesprächs").
    pub gespraeche: PathBuf,
    /// The home of the user on the host.
    pub heim: PathBuf,
    /// `PATH` of the harness.
    pub path: String,
    /// The programs.
    pub programme: Programme,
    /// The program of each harness.
    pub harness: BTreeMap<String, PathBuf>,
    /// Read-only program folders.
    pub programmordner: Vec<PathBuf>,
    /// The key file of each route.
    pub schluessel: BTreeMap<String, PathBuf>,
    /// The answer of the firm on the local CA (contract 8, section 12).
    pub ca_zulassung: String,
    /// Test build only: the bwrap of the direct way.
    pub bwrap: Option<PathBuf>,
    /// Test build only: the program of the tool cell (`einschluss::Profil::mit_zelle`); without it the fixed path of the
    /// package (fail closed where it is missing).
    pub zelle: Option<PathBuf>,
    /// Test build only: the harnesses taken as without an option to continue (column "Fortsetzen" with "keine").
    pub ohne_fortsetzen: Vec<String>,
    /// Test build only (`bereit_frist_ms`, within [`BEREIT_FRIST_MS`]): how long the program waits for the ready line of a
    /// child. `None` is the fixed limit of the program (10 s), the only one of the delivered build.
    pub bereit_frist: Option<std::time::Duration>,
    /// The files of the gate: the optional key `gate`, without it those of the installation
    /// ([`crate::gate::Gate::installation`]). Only the Linux order uses them.
    pub gate: crate::gate::Gate,
    /// The optional key `ausfuhrtor` (contract 1, section "Eigener Git-Ordner des Agenten"): with it an agent
    /// on a repository of the person works in a clone of his own with the hook of the export gate (step 6g).
    pub ausfuhrtor: Option<Ausfuhrtor>,
}

/// The key `ausfuhrtor` of the own configuration: `{"hookordner": "<absoluter Pfad>"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ausfuhrtor {
    /// The hook folder of the export gate as written. Step 6g checks it, not the reader: a value that is no absolute path, a
    /// folder that is missing or one owned by the account ends the start with 69, never a start without the gate.
    pub hookordner: String,
    /// Test build only (`konto`, a whole number): the account of `einrichtung-pruefen` in place of the own user id, so that a
    /// test can own the hook folder it makes. The delivered build refuses the key as unknown.
    pub konto: Option<u32>,
}

/// The optional key `ausfuhrtor`: `Ok(None)` without it, `Err(())` for a refused form; `konto` only when `nehmen` (the test
/// build).
fn ausfuhrtor_lesen(
    f: &mut Felder,
    pfad_gut: fn(&str) -> bool,
    nehmen: bool,
) -> Result<Option<Ausfuhrtor>, ()> {
    let Some(wert) = f.nehmen("ausfuhrtor") else {
        return Ok(None);
    };
    let mut a = Felder::aus(wert, pfad_gut).ok_or(())?;
    let hookordner = a.text("hookordner").ok_or(())?;
    let konto = match (nehmen, a.nehmen("konto")) {
        (_, None) => None,
        (true, Some(Wert::Ganzzahl(t))) => Some(t.parse::<u32>().map_err(|_| ())?),
        _ => return Err(()),
    };
    a.fertig().ok_or(())?;
    Ok(Some(Ausfuhrtor { hookordner, konto }))
}

/// The values of `bereit_frist_ms` the test build takes, in milliseconds: never shorter than the fixed limit of the
/// program (10 s), at most 120 s. A test under disk load gives the children more time to be ready: their start waits for
/// `fsync` and the transactions of the file system (measured up to 29.4 s), not for the program.
pub const BEREIT_FRIST_MS: std::ops::RangeInclusive<u64> = 10_000..=120_000;

/// The key `bereit_frist_ms`, taken from `f` when `nehmen` (the test build): `Ok(None)` without it, `Err` for a value that
/// is no integer within [`BEREIT_FRIST_MS`]. The delivered build leaves the key to the check for unknown keys.
fn bereit_frist(f: &mut Felder, nehmen: bool) -> Result<Option<std::time::Duration>, ()> {
    if !nehmen {
        return Ok(None);
    }
    match f.nehmen("bereit_frist_ms") {
        None => Ok(None),
        Some(Wert::Ganzzahl(t)) => t
            .parse::<u64>()
            .ok()
            .filter(|ms| BEREIT_FRIST_MS.contains(ms))
            .map(|ms| Some(std::time::Duration::from_millis(ms)))
            .ok_or(()),
        _ => Err(()),
    }
}

struct Felder {
    werte: Vec<(String, Wert)>,
    pfad_gut: fn(&str) -> bool,
}

impl Felder {
    fn aus(wert: Wert, pfad_gut: fn(&str) -> bool) -> Option<Felder> {
        match wert {
            Wert::Objekt(werte) => Some(Felder { werte, pfad_gut }),
            _ => None,
        }
    }

    fn hat(&self, name: &str) -> bool {
        self.werte.iter().any(|(n, _)| n == name)
    }

    fn nehmen(&mut self, name: &str) -> Option<Wert> {
        let i = self.werte.iter().position(|(n, _)| n == name)?;
        Some(self.werte.remove(i).1)
    }

    fn text(&mut self, name: &str) -> Option<String> {
        match self.nehmen(name)? {
            Wert::Text(t) => Some(t),
            _ => None,
        }
    }

    fn pfad(&mut self, name: &str) -> Option<PathBuf> {
        let t = self.text(name)?;
        (self.pfad_gut)(&t).then(|| PathBuf::from(t))
    }

    fn karte(&mut self, name: &str) -> Option<BTreeMap<String, PathBuf>> {
        let pfad_gut = self.pfad_gut;
        let Wert::Objekt(f) = self.nehmen(name)? else {
            return None;
        };
        f.into_iter()
            .map(|(k, w)| match w {
                Wert::Text(t) if pfad_gut(&t) => Some((k, PathBuf::from(t))),
                _ => None,
            })
            .collect()
    }

    fn fertig(self) -> Option<()> {
        self.werte.is_empty().then_some(())
    }
}

/// The key `gate`: the files of the gate, every path by the rule `pfad_gut`, `pi_recall` optional; in the test build also the
/// optional key `opencode_sha256` ([`crate::gate::Gate::opencode_soll`]), which the delivered build refuses as unknown.
fn gate_lesen(wert: Wert, pfad_gut: fn(&str) -> bool) -> Option<crate::gate::Gate> {
    let mut g = Felder::aus(wert, pfad_gut)?;
    let gate = crate::gate::Gate {
        programm: g.pfad("programm")?,
        copilot_policy: g.pfad("copilot_policy")?,
        pi_huelle: g.pfad("pi")?,
        pi_sha256: g
            .text("pi_sha256")
            .filter(|t| crate::gate::sha_form_gut(t))?,
        opencode_huelle: g.pfad("opencode")?,
        // optional: without the key the start of pi has no recall shell
        pi_recall: if g.hat("pi_recall") {
            Some(g.pfad("pi_recall")?)
        } else {
            None
        },
        // test build only: the sha256 of its own small programs of opencode; the delivered build refuses the key as unknown
        #[cfg(any(test, feature = "pruefbau"))]
        opencode_sha256: if g.hat("opencode_sha256") {
            Some(
                g.text("opencode_sha256")
                    .filter(|t| crate::gate::sha_form_gut(t))?,
            )
        } else {
            None
        },
    };
    g.fertig()?;
    Some(gate)
}

/// Reads the text of the configuration with the rule `pfad_gut` for every path. `None` for every fault: no JSON, an unknown
/// or missing key, a wrong type, a path that breaks the rule, a harness outside the table, a route that is no key.
#[must_use]
pub fn lesen_text(bytes: &[u8], pfad_gut: fn(&str) -> bool) -> Option<Konfig> {
    lesen_mit(bytes, pfad_gut, true)
}

/// The key `programme`, with `weiter` required only when `weiter_pflicht` ([`lesen_mit`]).
fn programme_lesen(
    wert: Wert,
    pfad_gut: fn(&str) -> bool,
    weiter_pflicht: bool,
) -> Option<Programme> {
    let mut p = Felder::aus(wert, pfad_gut)?;
    let programme = Programme {
        rangkern: p.pfad("rangkern")?,
        modellweg: p.pfad("modellweg")?,
        kind: p.pfad("kind")?,
        such_mcp: p.pfad("such_mcp")?,
        weiter: if weiter_pflicht || p.hat("weiter") {
            p.pfad("weiter")?
        } else {
            PathBuf::new()
        },
    };
    p.fertig()?;
    Some(programme)
}

/// [`lesen_text`], with `programme.weiter` required only when `weiter_pflicht`. Without it and without the key, the field is the
/// empty path; a key that is there is read by the rule `pfad_gut` as before.
fn lesen_mit(bytes: &[u8], pfad_gut: fn(&str) -> bool, weiter_pflicht: bool) -> Option<Konfig> {
    let mut f = Felder::aus(lesen(bytes).ok()?, pfad_gut)?;
    if f.nehmen("fassung")? != Wert::Ganzzahl("1".to_owned()) {
        return None;
    }
    let programme = programme_lesen(f.nehmen("programme")?, pfad_gut, weiter_pflicht)?;
    let harness = f.karte("harness")?;
    if harness
        .keys()
        .any(|h| !matches!(h.as_str(), "claude" | "copilot" | "pi" | "opencode"))
    {
        return None;
    }
    let schluessel = f.karte("schluessel")?;
    if !schluessel.keys().all(|r| einstellungen::ist_kennung(r)) {
        return None;
    }
    let programmordner = match f.nehmen("programmordner")? {
        Wert::Liste(l) => l
            .into_iter()
            .map(|w| match w {
                Wert::Text(t) if pfad_gut(&t) => Some(PathBuf::from(t)),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?,
        _ => return None,
    };
    let ca_zulassung = f.text("ca_zulassung")?;
    if !matches!(ca_zulassung.as_str(), "zugelassen" | "offen" | "abgelehnt") {
        return None;
    }
    let path = f.text("path")?;
    if path.is_empty() || path.chars().any(char::is_control) {
        return None;
    }
    let bwrap = if cfg!(feature = "pruefbau") && f.hat("bwrap") {
        Some(f.pfad("bwrap")?)
    } else {
        None
    };
    let zelle = if cfg!(feature = "pruefbau") && f.hat("zelle") {
        Some(f.pfad("zelle")?)
    } else {
        None
    };
    let ohne_fortsetzen = if cfg!(feature = "pruefbau") && f.hat("ohne_fortsetzen") {
        match f.nehmen("ohne_fortsetzen")? {
            Wert::Liste(l) => l
                .into_iter()
                .map(|w| match w {
                    Wert::Text(t) => Some(t),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()?,
            _ => return None,
        }
    } else {
        Vec::new()
    };
    let bereit_frist = bereit_frist(&mut f, cfg!(feature = "pruefbau")).ok()?;
    let gate = if f.hat("gate") {
        gate_lesen(f.nehmen("gate")?, pfad_gut)?
    } else {
        crate::gate::Gate::installation()
    };
    let ausfuhrtor = ausfuhrtor_lesen(&mut f, pfad_gut, cfg!(feature = "pruefbau")).ok()?;
    let k = Konfig {
        einstellungen: f.pfad("einstellungen")?,
        vault: f.pfad("vault")?,
        protokoll: f.pfad("protokoll")?,
        zustand: f.pfad("zustand")?,
        laufzeit: f.pfad("laufzeit")?,
        sitzungen: f.pfad("sitzungen")?,
        gespraeche: f.pfad("gespraeche")?,
        heim: f.pfad("heim")?,
        path,
        programme,
        harness,
        programmordner,
        schluessel,
        ca_zulassung,
        bwrap,
        zelle,
        ohne_fortsetzen,
        bereit_frist,
        gate,
        ausfuhrtor,
    };
    f.fertig()?;
    Some(k)
}

/// Reads the text of the configuration under Windows: the keys and checks of [`lesen_text`], every path after
/// `winpfad::ist_windows_pfad` (a drive letter, a colon, a backslash and at least one segment; no share, no device path).
/// `programme.weiter` is optional: the Windows package delivers no forwarder, and the order of Windows never uses it (decision of the
/// orchestrator, 11.12.2026). A key that is there is read and checked, so a file of the Linux form still passes. alt: required.
#[must_use]
pub fn lesen_text_windows(bytes: &[u8]) -> Option<Konfig> {
    lesen_mit(bytes, winpfad::ist_windows_pfad, false)
}

#[cfg(all(test, feature = "voll"))]
mod tests;
