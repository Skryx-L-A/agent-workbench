//! The takeover of a restore folder by its service at start (contract, section 20), service-neutral. The service gives the
//! check of the list (step 2), the creation of a file in its own class (step 5) and, for the decision point, the deletion
//! reconciliation (step 6); everything else stands here and runs on every system.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::format::{gleich, sha256_hex};
use crate::manifest::pfad_gueltig;

/// Largest `manifest.json` (section 20.1).
pub const MANIFEST_MAX: u64 = 16_777_216;

/// The codes of section 20.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abgelehnt {
    /// `rueckspiel.liste`
    Liste,
    /// `rueckspiel.manifest`
    Manifest,
    /// `rueckspiel.pruefsumme`
    Pruefsumme,
    /// `rueckspiel.schreiben`
    Schreiben,
    /// `rueckspiel.abgleich`
    Abgleich,
}

impl Abgelehnt {
    /// The name of the code.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Abgelehnt::Liste => "rueckspiel.liste",
            Abgelehnt::Manifest => "rueckspiel.manifest",
            Abgelehnt::Pruefsumme => "rueckspiel.pruefsumme",
            Abgelehnt::Schreiben => "rueckspiel.schreiben",
            Abgelehnt::Abgleich => "rueckspiel.abgleich",
        }
    }
}

/// What the service gives the takeover. A failure carries no detail: the takeover maps it to its own code.
#[allow(
    clippy::result_unit_err,
    reason = "the takeover names the code; the service only says yes or no"
)]
pub trait Dienst {
    /// Step 2: `pfad` (the folder, `manifest.json` or a file below `dateien`) carries exactly the list of section 20.1.
    fn liste_ok(&self, pfad: &Path) -> bool;
    /// Step 5: creates `pfad` new in the class of the service and writes `bytes` (Windows: `winsys::eigen_anlegen`).
    ///
    /// # Errors
    /// Any failure; the takeover then ends with `rueckspiel.schreiben`.
    fn anlegen(&self, pfad: &Path, bytes: &[u8]) -> Result<(), ()>;
    /// Step 6, only the decision point: the reconciliation with the deletion marks.
    ///
    /// # Errors
    /// Any failure; the takeover then ends with `rueckspiel.abgleich`.
    fn abgleich(&self) -> Result<(), ()>;
}

/// Runs steps 1 to 8 of section 20.2 on `ordner` for the service `dienst`, whose data lie in `ziel`. Gives the paths taken over
/// (empty when there was nothing to take over).
///
/// # Errors
/// The code of the first failing step; the folder then stays as it was.
pub fn uebernehmen(
    ordner: &Path,
    dienst: &str,
    ziel: &Path,
    d: &dyn Dienst,
) -> Result<Vec<String>, Abgelehnt> {
    // Step 1.
    let manifest_pfad = ordner.join("manifest.json");
    if fs::symlink_metadata(ordner).is_err() || fs::symlink_metadata(&manifest_pfad).is_err() {
        return Ok(Vec::new());
    }
    // Step 2.
    let dateien_ordner = ordner.join("dateien");
    let vorhanden = dateien_unter(&dateien_ordner);
    if !d.liste_ok(ordner)
        || !d.liste_ok(&manifest_pfad)
        || vorhanden.values().any(|p| !d.liste_ok(p))
    {
        return Err(Abgelehnt::Liste);
    }
    // Step 3.
    let eintraege = manifest_lesen(&manifest_pfad, dienst)?;
    // Step 4.
    if vorhanden.len() != eintraege.len() {
        return Err(Abgelehnt::Pruefsumme);
    }
    let mut inhalt = Vec::new();
    for (pfad, groesse, sha) in &eintraege {
        let p = vorhanden.get(pfad).ok_or(Abgelehnt::Pruefsumme)?;
        let b = fs::read(p).map_err(|_| Abgelehnt::Pruefsumme)?;
        if b.len() as u64 != *groesse || !gleich(sha256_hex(&b).as_bytes(), sha.as_bytes()) {
            return Err(Abgelehnt::Pruefsumme);
        }
        inhalt.push((pfad.clone(), b));
    }
    // Step 5: every file as `<pfad>.neu`, then each renamed.
    for (pfad, b) in &inhalt {
        let neu = neu_pfad(ziel, pfad);
        let _ = fs::remove_file(&neu);
        if let Some(e) = neu.parent() {
            fs::create_dir_all(e).map_err(|_| Abgelehnt::Schreiben)?;
        }
        d.anlegen(&neu, b).map_err(|()| Abgelehnt::Schreiben)?;
    }
    for (pfad, _) in &inhalt {
        fs::rename(neu_pfad(ziel, pfad), rel(ziel, pfad)).map_err(|_| Abgelehnt::Schreiben)?;
    }
    // Step 6.
    if dienst == "stelle" {
        d.abgleich().map_err(|()| Abgelehnt::Abgleich)?;
    }
    // Step 7 (the line) belongs to the service. Step 8: first the files, last `manifest.json`.
    for p in vorhanden.values() {
        let _ = fs::remove_file(p);
    }
    let _ = fs::remove_dir_all(&dateien_ordner);
    let _ = fs::remove_file(&manifest_pfad);
    Ok(inhalt.into_iter().map(|(p, _)| p).collect())
}

fn rel(basis: &Path, pfad: &str) -> PathBuf {
    pfad.split('/').fold(basis.to_path_buf(), |p, t| p.join(t))
}

fn neu_pfad(ziel: &Path, pfad: &str) -> PathBuf {
    rel(ziel, &format!("{pfad}.neu"))
}

fn dateien_unter(ordner: &Path) -> BTreeMap<String, PathBuf> {
    let mut aus = BTreeMap::new();
    let mut stapel = vec![(ordner.to_path_buf(), String::new())];
    while let Some((o, r)) = stapel.pop() {
        let Ok(it) = fs::read_dir(&o) else { continue };
        for e in it.filter_map(Result::ok) {
            let n = e.file_name().to_string_lossy().into_owned();
            let nr = if r.is_empty() { n } else { format!("{r}/{n}") };
            if e.path().is_dir() {
                stapel.push((e.path(), nr));
            } else {
                aus.insert(nr, e.path());
            }
        }
    }
    aus
}

/// Step 3: the form of section 20.1. Gives (path, size, sha256) per entry.
#[allow(
    clippy::many_single_char_names,
    reason = "f is the code, v, o, e, p, g and s the fields of the manifest"
)]
fn manifest_lesen(pfad: &Path, dienst: &str) -> Result<Vec<(String, u64, String)>, Abgelehnt> {
    let f = Abgelehnt::Manifest;
    let meta = fs::metadata(pfad).map_err(|_| f)?;
    if meta.len() > MANIFEST_MAX {
        return Err(f);
    }
    let roh = fs::read(pfad).map_err(|_| f)?;
    let v: Value = serde_json::from_slice(&roh).map_err(|_| f)?;
    if formate::kette::kanonisch(&v).map_err(|_| f)?.as_bytes() != roh.as_slice() {
        return Err(f);
    }
    let o = v.as_object().ok_or(f)?;
    let felder: Vec<&str> = o.keys().map(String::as_str).collect();
    if felder != ["dienst", "eintraege", "erstellt_ms", "fassung"]
        || o.get("fassung").and_then(Value::as_u64) != Some(1)
        || o.get("erstellt_ms").and_then(Value::as_u64).is_none()
        || o.get("dienst").and_then(Value::as_str) != Some(dienst)
    {
        return Err(f);
    }
    let mut aus: Vec<(String, u64, String)> = Vec::new();
    for e in o.get("eintraege").and_then(Value::as_array).ok_or(f)? {
        let e = e.as_object().ok_or(f)?;
        let felder: Vec<&str> = e.keys().map(String::as_str).collect();
        if felder != ["groesse", "pfad", "sha256"] {
            return Err(f);
        }
        let p = e.get("pfad").and_then(Value::as_str).ok_or(f)?;
        let g = e.get("groesse").and_then(Value::as_u64).ok_or(f)?;
        let s = e.get("sha256").and_then(Value::as_str).ok_or(f)?;
        if !pfad_gueltig(p, "windows") || s.len() != 64 || crate::format::hex_lesen(s).is_none() {
            return Err(f);
        }
        if aus.last().is_some_and(|(vor, _, _)| vor.as_str() >= p) {
            return Err(f);
        }
        aus.push((p.to_owned(), g, s.to_owned()));
    }
    Ok(aus)
}
