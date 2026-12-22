//! The readers of `wb pruefen` under Windows (contract `rust/spec/paket`, sections "Gemeinsam: Prüfbefehl", "Die sechs Prüfungen und
//! ihre Zustände", "Ausgabe und Codes"): the five checks `halter`, `wfp`, `einstellungen`, `vault` and `paketstand`.
//!
//! Two parts. The decisions (read values to a state) are pure and run on every system. What the machine says goes through the trait
//! [`Quelle`]; [`Echt`] is the real machine, built from the functions of `winsys` that exist, and a test uses a stand-in.
//!
//! Every reader is fail closed. What it cannot read (a right is missing, the limit of 10 s passes, a query fails, a value is
//! unknown, the form is not the expected one) is `nicht_pruefbar`. A green state comes from a positive proof only.
//!
//! The service queries and the registry read stand behind [`Echt`]: `halter` reads the service `wb-halter` and the listing of the pipe
//! folder (`dienstrahmen::sys::dienst_lesen`, `dienstrahmen::dienstlage::pipe_da`), `wfp` reads the service `wb-plattform` and the
//! filter engine (`plattform::sys::wfp_lesen`), `paketstand` reads the value `Version` of `HKLM\SOFTWARE\agent-workbench` after it has
//! checked who may write the key (`winsys::registry_deskriptor`, `winsys::registry_wert`). Their raw answers go through the pure
//! functions [`halter_roh`], [`wfp_roh`], [`schreiber_urteil`] and [`produktversion_aus`], which a stand-in tests on every system.

use std::io::Read as _;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::pruefen::{
    Einstellungen, Halter, PaketDetail, Paketstand, Vault, Wfp, WinLage, laufzeit_aus,
};
use super::{Echt, System};
use crate::lage::Abweichung;
use crate::manifest;
use dienstrahmen::dienstlage::DienstLage;
use winsys::{Art, Deskriptor, Sid};

#[cfg(test)]
mod tests;

/// The limit of one check (contract, "Frist": a check takes at most 10 s, then it is `nicht_pruefbar`).
pub const FRIST: Duration = Duration::from_secs(10);

/// The platform of the manifest of the Windows package.
pub const PLATTFORM: &str = "windows-x64";

/// The account of the service `wb-halter`.
pub const HALTER_KONTO: &str = "NT SERVICE\\wb-halter";

/// The name of the service of the holder at the service control manager.
pub const HALTER_DIENST: &str = "wb-halter";

/// The name of the pipe of the holder (`\\.\pipe\wb-halter`, holder contract 2.2 and 2.2a, step 4): the part after `\\.\pipe\`.
pub const HALTER_PIPE: &str = "wb-halter";

/// The key below `HKEY_LOCAL_MACHINE` that the installer writes the installed version to.
pub const VERSION_SCHLUESSEL: &str = "SOFTWARE\\agent-workbench";

/// The value of the installed version in [`VERSION_SCHLUESSEL`] (text, `REG_SZ`).
pub const VERSION_WERT: &str = "Version";

/// `REG_SZ` of `winnt.h`.
const REG_SZ: u32 = 1;

/// The longest version text that is read.
const VERSION_MAX: usize = 32;

/// The SID of `NT SERVICE\TrustedInstaller`.
const TRUSTEDINSTALLER: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

/// The rights of a key that let an account change it or its list or take it over: `KEY_SET_VALUE`, `KEY_CREATE_SUB_KEY`,
/// `KEY_CREATE_LINK`, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, `MAXIMUM_ALLOWED`, `GENERIC_ALL` and `GENERIC_WRITE`.
const SCHREIB_RECHTE: u32 = 0x0000_0002
    | 0x0000_0004
    | 0x0000_0020
    | 0x0001_0000
    | 0x0004_0000
    | 0x0008_0000
    | 0x0200_0000
    | 0x1000_0000
    | 0x4000_0000;

/// `INHERIT_ONLY_ACE`: the entry is only handed down to children and does not apply to the key itself.
const NUR_VERERBEN: u8 = 0x08;

/// The most bytes of `lauf.json` of a person (`laufdateien::DATEI_MAX`).
const LAUF_MAX: usize = 65_536;

/// The most bytes of the settings file read here; a larger file is `einst.zu_gross` without a parse.
const EINST_MAX: usize = 1_048_576;

/// The query failed or its answer has not the expected form: the check is not possible. No detail, as the output shows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nein;

/// What the service query says about `wb-halter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HalterRoh {
    /// The service is registered.
    pub eingetragen: bool,
    /// The account of the service, `None` when the query did not give it.
    pub konto: Option<String>,
    /// The service is started (state `RUNNING`).
    pub laeuft: bool,
    /// The pipe of the holder exists. A running service without it runs with the start form of `halter.json`.
    pub pipe: bool,
}

/// One known agent container and the blocks it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// The block for any loopback traffic at the layer of IPv4 (condition `FLAGS`, `FWP_CONDITION_FLAG_IS_LOOPBACK`).
    pub sperre_v4: bool,
    /// The same at the layer of IPv6.
    pub sperre_v6: bool,
}

/// What the filter engine says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WfpRoh {
    /// The service `wb-plattform` runs.
    pub dienst_laeuft: bool,
    /// The filter group of the workbench exists.
    pub gruppe: bool,
    /// Every known agent container, whole list read.
    pub container: Vec<Container>,
}

/// The machine, as `wb pruefen` reads it. `Err` is "not possible to read".
pub trait Quelle: Send + Sync + 'static {
    /// The service `wb-halter`.
    ///
    /// # Errors
    /// [`Nein`] when the service or its pipe cannot be asked.
    fn halter(&self) -> Result<HalterRoh, Nein>;
    /// The service `wb-plattform`, the filter group and the containers with their blocks.
    ///
    /// # Errors
    /// [`Nein`] when the service, the filter engine or the list of the containers cannot be read whole.
    fn wfp(&self) -> Result<WfpRoh, Nein>;
    /// Whether the run folder of the calling person (`%ProgramData%\agent-workbench\lauf\<SID>`) exists. `Ok(false)` is the state
    /// before the first project (decision of the orchestrator, 18.12.2026): the checks `halter`, `einstellungen` and `vault` are then
    /// "not yet applicable" instead of a finding.
    ///
    /// # Errors
    /// [`Nein`] when the existence cannot be told (a right is missing, the SID is not known); the state before the first project is
    /// then not assumed (fail closed).
    fn laufordner_da(&self) -> Result<bool, Nein>;
    /// The bytes of `lauf.json` of the calling person: the one configuration of the product that names the settings file and the vault
    /// (contract, section "Orte und Rechte", and "Annahme 4").
    ///
    /// # Errors
    /// [`Nein`] when the file is missing or cannot be read.
    fn lauf_json(&self) -> Result<Vec<u8>, Nein>;
    /// The bytes of the settings file at `pfad`; `Ok(None)` when it is missing or not readable for the person.
    ///
    /// # Errors
    /// [`Nein`] when the state of the file cannot be told.
    fn einstellungen(&self, pfad: &str) -> Result<Option<Vec<u8>>, Nein>;
    /// The vault folder at `pfad`.
    ///
    /// # Errors
    /// [`Nein`] when the state of the folder cannot be told.
    fn vault(&self, pfad: &str) -> Result<VaultBefund, Nein>;
    /// The bytes of `manifest.json` in the product folder; `Ok(None)` when it is missing.
    ///
    /// # Errors
    /// [`Nein`] when the file is there and cannot be read, or the product folder is not known.
    fn manifest(&self) -> Result<Option<Vec<u8>>, Nein>;
    /// The installed version (`ProductVersion` of the MSI).
    ///
    /// # Errors
    /// [`Nein`] when the version cannot be read from a place the administrators alone write.
    fn produktversion(&self) -> Result<String, Nein>;
    /// Size and `sha256` of the file `rel` (path of the manifest) in the product folder; `Ok(None)` when it is missing.
    ///
    /// # Errors
    /// [`Nein`] when the file is there and cannot be read.
    fn datei(&self, rel: &str) -> Result<Option<(u64, String)>, Nein>;
    /// Every file in the product folder, as a path with `/` relative to it, whole tree read.
    ///
    /// # Errors
    /// [`Nein`] when the tree cannot be read whole.
    fn alle_dateien(&self) -> Result<Vec<String>, Nein>;
}

/// What the query of the vault folder says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultBefund {
    /// A folder of the person, with the rights it should have.
    Ok,
    /// Missing.
    Fehlt,
    /// Not a folder (a file, a link).
    KeinOrdner,
    /// Another owner or a list that opens it to others.
    Rechte,
}

/// The raw answer for `halter` from the service query and, only for a running service, the query of the pipe. `dienst` is
/// `Ok(None)` for a service that is surely not registered; a state other than started or stopped (a start or stop that is still going
/// on, a pause) is `Err`: the check does not guess what it will become. The pipe is not asked for a service that is not started.
///
/// # Errors
/// [`Nein`] when a query fails or the service is in a state other than started or stopped.
pub fn halter_roh(
    dienst: Result<Option<DienstLage>, Nein>,
    pipe: impl FnOnce() -> Result<bool, Nein>,
) -> Result<HalterRoh, Nein> {
    let Some(lage) = dienst? else {
        return Ok(HalterRoh {
            eingetragen: false,
            konto: None,
            laeuft: false,
            pipe: false,
        });
    };
    let laeuft = lage.laeuft().ok_or(Nein)?;
    Ok(HalterRoh {
        eingetragen: true,
        konto: Some(lage.konto),
        laeuft,
        pipe: if laeuft { pipe()? } else { false },
    })
}

/// The raw answer for `wfp` from the service query and, only for a running service, the read of the engine. A service that is not
/// registered or not started is its own state without a look at the engine. The containers are those of the engine itself: every
/// `AppContainer` SID with a block of the service in the own sublayer (`plattform::wfp::sperr_container`), which is where the
/// service finds its projects after a restart; each with its blocks of both layers (`plattform::wfp::sperren_der_sid`).
///
/// # Errors
/// [`Nein`] when a query fails, the service is in a state other than started or stopped, or the engine cannot be read (a person who
/// is no administrator gets a code from the engine, not an empty list).
pub fn wfp_roh(
    dienst: Result<Option<DienstLage>, Nein>,
    engine: impl FnOnce() -> Result<plattform::wfp::Gelesen, Nein>,
) -> Result<WfpRoh, Nein> {
    let laeuft = match dienst? {
        None => false,
        Some(lage) => lage.laeuft().ok_or(Nein)?,
    };
    if !laeuft {
        return Ok(WfpRoh {
            dienst_laeuft: false,
            gruppe: false,
            container: Vec::new(),
        });
    }
    let g = engine()?;
    let container = plattform::wfp::sperr_container(&g.filter)
        .iter()
        .map(|sid| {
            let (v4, v6) = plattform::wfp::sperren_der_sid(&g.filter, sid);
            Container {
                sperre_v4: v4,
                sperre_v6: v6,
            }
        })
        .collect();
    Ok(WfpRoh {
        dienst_laeuft: true,
        gruppe: g.gruppe(),
        container,
    })
}

/// Whether only the administrators, `SYSTEM` and `TrustedInstaller` can write the key the descriptor `d` belongs to: the owner is one
/// of them (the owner can always change the list), and no other allowing entry that applies to the key itself holds a right of
/// [`SCHREIB_RECHTE`]. An entry that is only handed down to children does not apply to the key (the entry `CREATOR OWNER` of the
/// parent is of that kind). A denying entry takes nothing away from the others and counts for nothing.
#[must_use]
pub fn schreiber_urteil(d: &Deskriptor) -> bool {
    let vertraut = |sid: &Sid| {
        *sid == Sid::system()
            || *sid == Sid::administratoren()
            || Sid::aus_text(TRUSTEDINSTALLER).is_ok_and(|ti| *sid == ti)
    };
    vertraut(&d.besitzer)
        && d.eintraege.iter().all(|a| {
            !a.erlaubt
                || a.flags & NUR_VERERBEN != 0
                || a.maske & SCHREIB_RECHTE == 0
                || vertraut(&a.sid)
        })
}

/// The installed version from the key of the installer: the descriptor of the key first, the value only if it passes. `Err` for a
/// descriptor that cannot be read (a missing key is one: nothing proves the version), for one that lets another account write the
/// key, for a missing value, one of another type than `REG_SZ`, and a text that is no version (empty, longer than 32 bytes or with a
/// character other than a digit or a dot). The value is not read when the descriptor fails.
///
/// # Errors
/// [`Nein`] for each of the above.
pub fn produktversion_aus(
    schluessel: Result<Deskriptor, Nein>,
    wert: impl FnOnce() -> Result<Option<(u32, String)>, Nein>,
) -> Result<String, Nein> {
    if !schreiber_urteil(&schluessel?) {
        return Err(Nein);
    }
    match wert()? {
        Some((REG_SZ, text))
            if !text.is_empty()
                && text.len() <= VERSION_MAX
                && text.bytes().all(|b| b.is_ascii_digit() || b == b'.') =>
        {
            Ok(text)
        }
        _ => Err(Nein),
    }
}

/// The query of one service as the trait wants it: `Ok(None)` for a service that is surely not registered, `Err` for every failure.
fn dienst_lage(name: &str) -> Result<Option<DienstLage>, Nein> {
    dienstrahmen::sys::dienst_lesen(name).map_err(|_| Nein)
}

/// The state of `halter` (contract: registered, under `NT SERVICE\wb-halter`, started, not with the start form).
#[must_use]
pub fn halter_urteil(roh: Result<HalterRoh, Nein>) -> Halter {
    let Ok(r) = roh else {
        return Halter::NichtPruefbar;
    };
    if !r.eingetragen {
        return Halter::Fehlt;
    }
    match &r.konto {
        None => return Halter::NichtPruefbar,
        Some(k) if !k.eq_ignore_ascii_case(HALTER_KONTO) => return Halter::Konto,
        Some(_) => {}
    }
    if !r.laeuft {
        Halter::Gestoppt
    } else if !r.pipe {
        Halter::Unkonfiguriert
    } else {
        Halter::Ok
    }
}

/// Whether `laufordner_da` says that no person has a run folder yet. Only a sure "no" counts; a failed query is not "before the first
/// project" (fail closed).
fn vor_dem_ersten_projekt(laufordner: Result<bool, Nein>) -> bool {
    laufordner == Ok(false)
}

/// The state of `halter` before the first project: the start form of the holder (no pipe) is then a note, not a finding. Every other
/// state, and the same state with a run folder, stays as it is.
#[must_use]
pub fn halter_vor_projekt(halter: Halter, laufordner: Result<bool, Nein>) -> Halter {
    if halter == Halter::Unkonfiguriert && vor_dem_ersten_projekt(laufordner) {
        Halter::NochNichtAnwendbar
    } else {
        halter
    }
}

/// The state of `wfp`: service, group, then every known container with both blocks.
#[must_use]
pub fn wfp_urteil(roh: Result<WfpRoh, Nein>) -> Wfp {
    let Ok(r) = roh else {
        return Wfp::NichtPruefbar;
    };
    if !r.dienst_laeuft {
        Wfp::DienstFehlt
    } else if !r.gruppe {
        Wfp::FilterFehlt
    } else if r.container.iter().any(|c| !(c.sperre_v4 && c.sperre_v6)) {
        Wfp::SperreFehlt
    } else if r.container.is_empty() {
        // the engine is the only list of the containers: an empty one is no proof that nothing is missing (decision of the
        // orchestrator, 16.12.2026), so it is never `ok`. Before the first project the blocks are not yet applicable: rc 20 with
        // a note, never 0 and never a finding (decision of the orchestrator, 18.12.2026; alt: `nicht_pruefbar`, rc 1).
        Wfp::NochNichtAnwendbar
    } else {
        Wfp::Ok
    }
}

/// The two paths that `lauf.json` names: the settings file and the vault. Both must be text; a missing key, another type, a repeated
/// key or no JSON object gives `Nein` (fail closed).
///
/// # Errors
/// [`Nein`] for every form other than the expected one.
pub fn lauf_pfade(bytes: &[u8]) -> Result<(String, String), Nein> {
    if bytes.len() > LAUF_MAX || bytes.starts_with(&[0xef, 0xbb, 0xbf]) {
        return Err(Nein);
    }
    let wert = crate::ohne_doppel::lesen(bytes).map_err(|_| Nein)?;
    let text = |k: &str| {
        wert.get(k)
            .and_then(serde_json::Value::as_str)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .ok_or(Nein)
    };
    Ok((text("einstellungen")?, text("vault")?))
}

/// The state of `einstellungen` from the bytes of the file: valid after contract 2 is `ok`, an invalid one names its `einst.*` code.
#[must_use]
pub fn einstellungen_urteil(bytes: Result<Option<Vec<u8>>, Nein>) -> Einstellungen {
    match bytes {
        Err(Nein) => Einstellungen::NichtPruefbar,
        Ok(None) => Einstellungen::Fehlt,
        Ok(Some(b)) if b.len() > EINST_MAX => Einstellungen::Ungueltig("einst.zu_gross".to_owned()),
        Ok(Some(b)) => match einstellungen::lesen(&b) {
            Ok(_) => Einstellungen::Ok,
            Err(f) => Einstellungen::Ungueltig(f.code().to_owned()),
        },
    }
}

/// The state of `vault` from the query.
#[must_use]
pub fn vault_urteil(befund: Result<VaultBefund, Nein>) -> Vault {
    match befund {
        Err(Nein) => Vault::NichtPruefbar,
        Ok(VaultBefund::Ok) => Vault::Ok,
        Ok(VaultBefund::Fehlt) => Vault::Fehlt,
        Ok(VaultBefund::KeinOrdner) => Vault::KeinOrdner,
        Ok(VaultBefund::Rechte) => Vault::Rechte,
    }
}

/// The check `paketstand`: the manifest, then kind of build, version and files. Everything the check needs is read before a state is
/// given; one failed query or a passed `bis` makes the whole check `nicht_pruefbar`, so a partial look never gives `ok`.
pub fn paketstand_sammeln(q: &dyn Quelle, bis: Instant) -> (Paketstand, PaketDetail) {
    let leer = |z| (z, PaketDetail::default());
    let roh = match q.manifest() {
        Err(Nein) => return leer(Paketstand::NichtPruefbar),
        Ok(None) => return leer(Paketstand::ManifestFehlt),
        Ok(Some(b)) => b,
    };
    let Ok(m) = manifest::pruefen_fuer(&roh, PLATTFORM) else {
        return leer(Paketstand::ManifestUngueltig);
    };
    let Ok(installiert) = q.produktversion() else {
        return leer(Paketstand::NichtPruefbar);
    };
    let mut dateien: Vec<(String, Abweichung)> = Vec::new();
    for d in &m.dateien {
        if Instant::now() > bis {
            return leer(Paketstand::NichtPruefbar);
        }
        match q.datei(&d.pfad) {
            Err(Nein) => return leer(Paketstand::NichtPruefbar),
            Ok(None) => dateien.push((d.pfad.clone(), Abweichung::Fehlt)),
            Ok(Some((groesse, sha))) => {
                if groesse != d.groesse || sha != d.sha256 {
                    dateien.push((d.pfad.clone(), Abweichung::Abweichend));
                }
            }
        }
    }
    let Ok(alle) = q.alle_dateien() else {
        return leer(Paketstand::NichtPruefbar);
    };
    // The paths of the manifest are lower case; Windows compares names without case.
    let gelistet: std::collections::BTreeSet<String> =
        m.dateien.iter().map(|d| d.pfad.to_lowercase()).collect();
    for pfad in alle {
        if pfad.to_lowercase() != MANIFEST_ORT && !gelistet.contains(&pfad.to_lowercase()) {
            dateien.push((pfad, Abweichung::Fremd));
        }
    }
    for (pfad, _) in &mut dateien {
        *pfad = crate::bewerte::kuerzen(pfad);
    }
    (
        Paketstand::Ok,
        PaketDetail {
            testbau: m.testbau,
            version_abweichend: installiert.trim() != m.version,
            dateien,
        },
    )
}

/// The place of the manifest in the product folder (it never stands in its own list).
const MANIFEST_ORT: &str = "manifest.json";

/// One finished check.
enum Teil {
    Halter(Halter),
    Wfp(Wfp),
    Einstellungen(Einstellungen),
    Vault(Vault),
    Paketstand(Paketstand, PaketDetail),
}

/// Collects the five checks of the machine `q` and joins them with the load check `laufzeit` to the state of `wb pruefen`. The five
/// run side by side; every one that does not answer within `frist` is `nicht_pruefbar`, as is one whose thread ends in a panic.
/// The inputs `konten` and `stelle` stay as `WinLage::nicht_pruefbar` has them: the contract does not say how to read them (OPEN).
pub fn sammeln(
    q: &Arc<impl Quelle>,
    laufzeit: &Result<(), plattform::ladepfad::Befund>,
    frist: Duration,
) -> WinLage {
    let (tx, rx) = mpsc::channel::<Teil>();
    let bis = Instant::now() + frist;
    let start = |f: fn(&dyn Quelle, Instant) -> Teil| {
        let (q, tx) = (Arc::clone(q), tx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(f(&*q, bis));
        });
    };
    start(|q, _| {
        let h = halter_urteil(q.halter());
        // only the start form needs the answer about the run folder
        Teil::Halter(if h == Halter::Unkonfiguriert {
            halter_vor_projekt(h, q.laufordner_da())
        } else {
            h
        })
    });
    start(|q, _| Teil::Wfp(wfp_urteil(q.wfp())));
    start(|q, _| {
        Teil::Einstellungen(match q.lauf_json().and_then(|b| lauf_pfade(&b)) {
            Ok((pfad, _)) => einstellungen_urteil(q.einstellungen(&pfad)),
            Err(Nein) if vor_dem_ersten_projekt(q.laufordner_da()) => {
                Einstellungen::NochNichtAnwendbar
            }
            Err(Nein) => Einstellungen::NichtPruefbar,
        })
    });
    start(|q, _| {
        Teil::Vault(match q.lauf_json().and_then(|b| lauf_pfade(&b)) {
            Ok((_, pfad)) => vault_urteil(q.vault(&pfad)),
            Err(Nein) if vor_dem_ersten_projekt(q.laufordner_da()) => Vault::NochNichtAnwendbar,
            Err(Nein) => Vault::NichtPruefbar,
        })
    });
    start(|q, bis| {
        let (p, d) = paketstand_sammeln(q, bis);
        Teil::Paketstand(p, d)
    });
    drop(tx);
    let mut lage = WinLage {
        laufzeit: laufzeit_aus(laufzeit),
        ..WinLage::nicht_pruefbar()
    };
    while let Some(rest) = bis.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(rest) {
            Ok(Teil::Halter(h)) => lage.halter = h,
            Ok(Teil::Wfp(w)) => lage.wfp = w,
            Ok(Teil::Einstellungen(e)) => lage.einstellungen = e,
            Ok(Teil::Vault(v)) => lage.vault = v,
            Ok(Teil::Paketstand(p, d)) => {
                lage.paketstand = p;
                lage.paket = d;
            }
            Err(_) => break,
        }
    }
    lage
}

/// The state of `wb pruefen` for the real machine. The runtime of the program is the load check of the platform service.
#[must_use]
pub fn sammeln_echt(laufzeit: &Result<(), plattform::ladepfad::Befund>) -> WinLage {
    sammeln(&Arc::new(Echt), laufzeit, FRIST)
}

/// The path of `lauf.json` of the calling person: `%ProgramData%\agent-workbench\lauf\<SID>\lauf.json`.
fn lauf_pfad() -> Result<std::path::PathBuf, Nein> {
    let sid = winsys::eigene_sid().map_err(|_| Nein)?;
    let mut p = winsys::programmdaten().map_err(|_| Nein)?;
    p.push("agent-workbench");
    p.push("lauf");
    p.push(sid.text());
    p.push("lauf.json");
    Ok(p)
}

/// Reads at most `max` bytes of `datei`; more than `max` is `Nein` (a file of another size than the contract allows).
fn lesen_bis(mut datei: std::fs::File, max: usize) -> Result<Vec<u8>, Nein> {
    let mut b = Vec::new();
    (&mut datei)
        .take(max as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|_| Nein)?;
    if b.len() > max { Err(Nein) } else { Ok(b) }
}

impl Quelle for Echt {
    /// The service `wb-halter` at the service control manager (right of a person: status and configuration of the service; an
    /// administrator is not needed unless the list of the service says so) and, for a running service, the listing of the pipe
    /// folder. No pipe is opened.
    fn halter(&self) -> Result<HalterRoh, Nein> {
        halter_roh(dienst_lage(HALTER_DIENST), || {
            dienstrahmen::dienstlage::pipe_da(HALTER_PIPE).map_err(|_| Nein)
        })
    }

    /// The service `wb-plattform` at the service control manager and, for a running service, the filter engine
    /// (`plattform::sys::wfp_lesen`; administrator, hergeleitet). Reads only: no transaction, no filter is added or deleted.
    fn wfp(&self) -> Result<WfpRoh, Nein> {
        wfp_roh(dienst_lage(plattform::wfp::DIENST), || {
            plattform::sys::wfp_lesen().map_err(|_| Nein)
        })
    }

    /// The existence of the folder of the calling person under `lauf`, asked without following a link: any entry there (also a file
    /// or a link) is "there", so that `lauf.json` is read and judged. Only "not found" is "no run folder"; every other error is
    /// `Nein`.
    fn laufordner_da(&self) -> Result<bool, Nein> {
        let datei = lauf_pfad()?;
        let ordner = datei.parent().ok_or(Nein)?;
        match std::fs::symlink_metadata(ordner) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err(Nein),
        }
    }

    fn lauf_json(&self) -> Result<Vec<u8>, Nein> {
        let eigene = winsys::eigene_sid().map_err(|_| Nein)?;
        let datei =
            winsys::verwaltet_oeffnen(&lauf_pfad()?, Art::Datei, &eigene).map_err(|_| Nein)?;
        lesen_bis(datei, LAUF_MAX)
    }

    fn einstellungen(&self, pfad: &str) -> Result<Option<Vec<u8>>, Nein> {
        use winsys::Fehler as F;
        match winsys::eigen_oeffnen(std::path::Path::new(pfad), Art::Datei, true) {
            Ok(d) => {
                // one byte more than the limit, so that `einstellungen_urteil` sees a file that is too large
                let mut b = Vec::new();
                (&d).take(EINST_MAX as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|_| Nein)?;
                Ok(Some(b))
            }
            // missing, or not the file of the person (another owner, open list, link, folder): not readable for the check
            Err(F::Fehlt | F::Fremd | F::Offen | F::Umgelenkt | F::Art) => Ok(None),
            Err(_) => Err(Nein),
        }
    }

    fn vault(&self, pfad: &str) -> Result<VaultBefund, Nein> {
        use winsys::Fehler as F;
        match winsys::eigen_oeffnen(std::path::Path::new(pfad), Art::Ordner, true) {
            Ok(_) => Ok(VaultBefund::Ok),
            Err(F::Fehlt) => Ok(VaultBefund::Fehlt),
            Err(F::Art | F::Umgelenkt) => Ok(VaultBefund::KeinOrdner),
            Err(F::Fremd | F::Offen) => Ok(VaultBefund::Rechte),
            Err(_) => Err(Nein),
        }
    }

    fn manifest(&self) -> Result<Option<Vec<u8>>, Nein> {
        let ordner = System::installation(self).map_err(|_| Nein)?;
        let pfad = std::path::Path::new(&ordner).join("manifest.json");
        match winsys::ungefolgt_oeffnen(&pfad, Art::Datei) {
            Ok(d) => lesen_bis(d, manifest::GRENZE).map(Some),
            Err(winsys::Fehler::Fehlt) => Ok(None),
            Err(_) => Err(Nein),
        }
    }

    /// The value `Version` of `HKLM\SOFTWARE\agent-workbench` (text), which the installer writes. The list of the key is read first
    /// and must let only the administrators, `SYSTEM` and `TrustedInstaller` write ([`schreiber_urteil`]); the key is readable
    /// for a person. The version of the crate is no proof (`env!("CARGO_PKG_VERSION")` names the build, not the registration).
    fn produktversion(&self) -> Result<String, Nein> {
        produktversion_aus(
            winsys::registry_deskriptor(VERSION_SCHLUESSEL).map_err(|_| Nein),
            || winsys::registry_wert(VERSION_SCHLUESSEL, VERSION_WERT).map_err(|_| Nein),
        )
    }

    fn datei(&self, rel: &str) -> Result<Option<(u64, String)>, Nein> {
        let ordner = System::installation(self).map_err(|_| Nein)?;
        let pfad = std::path::Path::new(&ordner).join(rel.replace('/', "\\"));
        match winsys::ungefolgt_oeffnen(&pfad, Art::Datei) {
            Ok(mut d) => {
                let groesse = d.metadata().map_err(|_| Nein)?.len();
                let sha =
                    winsys::sha256_strom(&mut d, groesse.saturating_add(1)).map_err(|_| Nein)?;
                Ok(Some((groesse, sha)))
            }
            Err(winsys::Fehler::Fehlt) => Ok(None),
            // a link or a folder where the manifest lists a file is a file that differs, not a missing one
            Err(winsys::Fehler::Umgelenkt | winsys::Fehler::Art) => {
                Ok(Some((u64::MAX, String::new())))
            }
            Err(_) => Err(Nein),
        }
    }

    fn alle_dateien(&self) -> Result<Vec<String>, Nein> {
        let ordner = System::installation(self).map_err(|_| Nein)?;
        let wurzel = std::path::PathBuf::from(&ordner);
        let mut aus = Vec::new();
        let mut stapel = vec![wurzel.clone()];
        while let Some(o) = stapel.pop() {
            for e in std::fs::read_dir(&o).map_err(|_| Nein)? {
                let e = e.map_err(|_| Nein)?;
                let art = e.file_type().map_err(|_| Nein)?;
                if art.is_dir() {
                    stapel.push(e.path());
                } else {
                    let rel = e
                        .path()
                        .strip_prefix(&wurzel)
                        .map_err(|_| Nein)?
                        .to_path_buf();
                    let text = rel.to_str().ok_or(Nein)?.replace('\\', "/");
                    aus.push(text);
                }
            }
        }
        Ok(aus)
    }
}
