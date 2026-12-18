//! The journal: lock, stack of runs, the bytes before each write, manifest, report and log line (rules U10, U11, U13).
//!
//! The format of the files below the journal folder is free, except the lock `<journal>/sperre`. Here every run has a
//! folder `lauf-<nnnn>` with `lauf.json` (state, files, folders, units, manifest), `vorher-<i>` (the bytes of file `i`
//! before the run), the report and the log line. Every file is written through a temporary file in the same folder and a
//! rename; `lauf.json` is written last, so a start that broke off before it leaves no run behind.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use formate::kette::sha256_hex;
use serde_json::{Value, json};

use crate::Fehler;
use crate::ausgabe::{Bericht, Protokollzeile, json_bytes};

/// The files a way back restores, each with the content it had before the run (`None`: it did not exist).
pub type Vorzustand = Vec<(PathBuf, Option<String>)>;

/// The name of the lock file.
pub const SPERRE: &str = "sperre";
/// The state file of a run.
pub const LAUF_DATEI: &str = "lauf.json";
/// The report of the step `apply`.
pub const BERICHT: &str = "bericht.json";
/// The log line of the step `apply`.
pub const PROTOKOLLZEILE: &str = "protokollzeile.json";
/// The report of the step `rollback`.
pub const RUECKWEG_BERICHT: &str = "rueckweg-bericht.json";
/// The log line of the step `rollback`.
pub const RUECKWEG_PROTOKOLLZEILE: &str = "rueckweg-protokollzeile.json";

/// The state of one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zustand {
    /// Opened, not finished: the journal is open.
    Begonnen,
    /// Finished.
    Fertig,
    /// Taken back.
    Zurueckgerollt,
}

impl Zustand {
    /// The word in `lauf.json`.
    fn text(self) -> &'static str {
        match self {
            Zustand::Begonnen => "begonnen",
            Zustand::Fertig => "fertig",
            Zustand::Zurueckgerollt => "zurueckgerollt",
        }
    }

    /// The state of a word of `lauf.json`.
    fn aus_text(text: &str) -> Option<Self> {
        match text {
            "begonnen" => Some(Zustand::Begonnen),
            "fertig" => Some(Zustand::Fertig),
            "zurueckgerollt" => Some(Zustand::Zurueckgerollt),
            _ => None,
        }
    }
}

/// One output file of a run: its path and its bytes before (`None`: it was missing) and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datei {
    /// The path as given on the command line (the caller hands it over resolved and absolute).
    pub pfad: PathBuf,
    /// The bytes before the run.
    pub vorher: Option<Vec<u8>>,
    /// The sha256 after the run.
    pub nachher: String,
}

/// One run on the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lauf {
    /// The number, from 1.
    pub nummer: u32,
    /// The state.
    pub zustand: Zustand,
    /// The output files.
    pub dateien: Vec<Datei>,
    /// Folders the run created for its outputs, removed by the way back when empty.
    pub angelegt: Vec<PathBuf>,
    /// The units of the vault at the run: path to sha256.
    pub einheiten: BTreeMap<String, String>,
    /// The manifest of the vault at the run.
    pub manifest: BTreeMap<String, String>,
}

/// The lock; dropping it removes `<journal>/sperre`.
#[derive(Debug)]
pub struct Sperre {
    pfad: PathBuf,
}

impl Drop for Sperre {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.pfad);
    }
}

/// An opened journal folder.
#[derive(Debug)]
pub struct Journal {
    /// The journal folder.
    pub ordner: PathBuf,
    /// The runs, the oldest first.
    pub laeufe: Vec<Lauf>,
}

/// The folder name of a run.
fn lauf_name(nummer: u32) -> String {
    format!("lauf-{nummer:04}")
}

/// The path text of a file for `lauf.json`.
fn pfad_text(pfad: &Path) -> Result<&str, Fehler> {
    pfad.to_str().ok_or(Fehler::SchreibenFehlgeschlagen)
}

/// The sha256 of every value of a map as a JSON object.
fn karte_json(karte: &BTreeMap<String, String>) -> Value {
    Value::Object(
        karte
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect(),
    )
}

/// A JSON object of texts as a map; `None` for any other form.
fn karte_aus_json(wert: &Value) -> Option<BTreeMap<String, String>> {
    wert.as_object()?
        .iter()
        .map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
        .collect()
}

/// The bytes of `lauf.json`.
fn lauf_bytes(lauf: &Lauf) -> Result<Vec<u8>, Fehler> {
    let mut dateien = Vec::with_capacity(lauf.dateien.len());
    for (i, d) in lauf.dateien.iter().enumerate() {
        let vorher = d.vorher.as_ref().map(|_| format!("vorher-{i}"));
        dateien.push(json!({"pfad": pfad_text(&d.pfad)?, "vorher": vorher, "nachher": d.nachher}));
    }
    let mut angelegt = Vec::with_capacity(lauf.angelegt.len());
    for a in &lauf.angelegt {
        angelegt.push(Value::String(pfad_text(a)?.to_owned()));
    }
    let wert = json!({
        "fassung": 1,
        "nummer": lauf.nummer,
        "zustand": lauf.zustand.text(),
        "dateien": dateien,
        "angelegt": angelegt,
        "einheiten": karte_json(&lauf.einheiten),
        "manifest": karte_json(&lauf.manifest),
    });
    Ok(json_bytes(&wert))
}

/// Reads `lauf.json` of the run folder `ordner` with number `nummer`; `None` for any other form.
fn lauf_aus_bytes(bytes: &[u8], ordner: &Path, nummer: u32) -> Option<Lauf> {
    let wert: Value = serde_json::from_slice(bytes).ok()?;
    let o = wert.as_object()?;
    if o.get("fassung")?.as_u64()? != 1 || o.get("nummer")?.as_u64()? != u64::from(nummer) {
        return None;
    }
    let zustand = Zustand::aus_text(o.get("zustand")?.as_str()?)?;
    let mut dateien = Vec::new();
    for (i, d) in o.get("dateien")?.as_array()?.iter().enumerate() {
        let d = d.as_object()?;
        let vorher = match d.get("vorher")? {
            Value::Null => None,
            Value::String(name) if *name == format!("vorher-{i}") => {
                Some(fs::read(ordner.join(name)).ok()?)
            }
            _ => return None,
        };
        dateien.push(Datei {
            pfad: PathBuf::from(d.get("pfad")?.as_str()?),
            vorher,
            nachher: d.get("nachher")?.as_str()?.to_owned(),
        });
    }
    let angelegt = o
        .get("angelegt")?
        .as_array()?
        .iter()
        .map(|a| Some(PathBuf::from(a.as_str()?)))
        .collect::<Option<Vec<_>>>()?;
    Some(Lauf {
        nummer,
        zustand,
        dateien,
        angelegt,
        einheiten: karte_aus_json(o.get("einheiten")?)?,
        manifest: karte_aus_json(o.get("manifest")?)?,
    })
}

impl Journal {
    /// Reads the journal; a missing folder is an empty journal.
    ///
    /// # Errors
    ///
    /// [`Fehler::JournalOffen`] when the lock is there, [`Fehler::Unlesbar`] for a journal of another form.
    pub fn lesen(ordner: &Path) -> Result<Self, Fehler> {
        if fs::symlink_metadata(ordner.join(SPERRE)).is_ok() {
            return Err(Fehler::JournalOffen);
        }
        Self::laden(ordner)
    }

    /// Reads the runs without looking at the lock.
    fn laden(ordner: &Path) -> Result<Self, Fehler> {
        let unlesbar = || Fehler::Unlesbar("journal");
        let mut nummern = Vec::new();
        match fs::read_dir(ordner) {
            Ok(eintraege) => {
                for eintrag in eintraege {
                    let name = eintrag
                        .map_err(|_| unlesbar())?
                        .file_name()
                        .to_string_lossy()
                        .into_owned();
                    if let Some(n) = name
                        .strip_prefix("lauf-")
                        .and_then(|s| s.parse::<u32>().ok())
                        && lauf_name(n) == name
                    {
                        nummern.push(n);
                    }
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Err(unlesbar()),
        }
        nummern.sort_unstable();
        let mut laeufe = Vec::new();
        for n in nummern {
            let lauf_ordner = ordner.join(lauf_name(n));
            match fs::read(lauf_ordner.join(LAUF_DATEI)) {
                Ok(bytes) => {
                    laeufe.push(lauf_aus_bytes(&bytes, &lauf_ordner, n).ok_or_else(unlesbar)?);
                }
                // A start that broke off before `lauf.json` left no run.
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => return Err(unlesbar()),
            }
        }
        Ok(Journal {
            ordner: ordner.to_path_buf(),
            laeufe,
        })
    }

    /// Reads the runs again after the lock is taken, so that a run finished in between is seen.
    ///
    /// # Errors
    ///
    /// [`Fehler::Unlesbar`] for a journal of another form.
    pub fn neu_laden(&mut self, _sperre: &Sperre) -> Result<(), Fehler> {
        self.laeufe = Self::laden(&self.ordner)?.laeufe;
        Ok(())
    }

    /// Takes the lock by creating `<journal>/sperre` exclusively.
    ///
    /// # Errors
    ///
    /// [`Fehler::JournalOffen`] when it exists, [`Fehler::SchreibenFehlgeschlagen`] otherwise.
    pub fn sperren(&self) -> Result<Sperre, Fehler> {
        fs::create_dir_all(&self.ordner).map_err(|_| Fehler::SchreibenFehlgeschlagen)?;
        let pfad = self.ordner.join(SPERRE);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pfad)
        {
            Ok(_) => Ok(Sperre { pfad }),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(Fehler::JournalOffen),
            Err(_) => Err(Fehler::SchreibenFehlgeschlagen),
        }
    }

    /// The last run that is not taken back, if any.
    #[must_use]
    pub fn letzter_offener(&self) -> Option<&Lauf> {
        self.laeufe
            .iter()
            .rev()
            .find(|l| l.zustand != Zustand::Zurueckgerollt)
    }

    /// The state for `check`: `keins`, `fertig`, `offen` or `zurueckgerollt`.
    #[must_use]
    pub fn zustand_text(&self) -> &'static str {
        match self.letzter_offener() {
            Some(l) if l.zustand == Zustand::Begonnen => "offen",
            Some(_) => "fertig",
            None if self.laeufe.is_empty() => "keins",
            None => "zurueckgerollt",
        }
    }

    /// The number of the next run.
    #[must_use]
    pub fn naechste_nummer(&self) -> u32 {
        self.laeufe.last().map_or(1, |l| l.nummer + 1)
    }

    /// The folder of a run.
    fn lauf_ordner(&self, nummer: u32) -> PathBuf {
        self.ordner.join(lauf_name(nummer))
    }

    /// Writes a new run in state `begonnen` with the bytes before and the manifest, before any output is written.
    ///
    /// # Errors
    ///
    /// [`Fehler::SchreibenFehlgeschlagen`].
    pub fn beginnen(&mut self, mut lauf: Lauf, _sperre: &Sperre) -> Result<(), Fehler> {
        lauf.zustand = Zustand::Begonnen;
        let ordner = self.lauf_ordner(lauf.nummer);
        fs::create_dir_all(&ordner).map_err(|_| Fehler::SchreibenFehlgeschlagen)?;
        for (i, d) in lauf.dateien.iter().enumerate() {
            if let Some(bytes) = &d.vorher {
                atomar_schreiben(&ordner.join(format!("vorher-{i}")), bytes)?;
            }
        }
        atomar_schreiben(&ordner.join(LAUF_DATEI), &lauf_bytes(&lauf)?)?;
        self.laeufe.push(lauf);
        Ok(())
    }

    /// Sets the state of the run at `stelle` and writes its `lauf.json`.
    fn zustand_setzen(&mut self, stelle: usize, zustand: Zustand) -> Result<(), Fehler> {
        let Some(lauf) = self.laeufe.get_mut(stelle) else {
            return Err(Fehler::SchreibenFehlgeschlagen);
        };
        lauf.zustand = zustand;
        let bytes = lauf_bytes(lauf)?;
        let ordner = self.ordner.join(lauf_name(lauf.nummer));
        atomar_schreiben(&ordner.join(LAUF_DATEI), &bytes)
    }

    /// Writes report and log line and sets the last run to `fertig`.
    ///
    /// # Errors
    ///
    /// [`Fehler::SchreibenFehlgeschlagen`].
    pub fn abschliessen(
        &mut self,
        bericht: &Bericht,
        zeile: &Protokollzeile,
        _sperre: &Sperre,
    ) -> Result<(), Fehler> {
        let Some(stelle) = self.laeufe.len().checked_sub(1) else {
            return Err(Fehler::SchreibenFehlgeschlagen);
        };
        let ordner = self.lauf_ordner(self.laeufe[stelle].nummer);
        atomar_schreiben(&ordner.join(BERICHT), &bericht.bytes())?;
        atomar_schreiben(&ordner.join(PROTOKOLLZEILE), &zeile.bytes())?;
        self.zustand_setzen(stelle, Zustand::Fertig)
    }

    /// The report of the step `apply` of a run, if it was written.
    #[must_use]
    pub fn bericht_lesen(&self, nummer: u32) -> Option<Value> {
        let bytes = fs::read(self.lauf_ordner(nummer).join(BERICHT)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Writes report and log line of the way back into the folder of the run.
    ///
    /// # Errors
    ///
    /// [`Fehler::SchreibenFehlgeschlagen`].
    pub fn rueckweg_schreiben(
        &self,
        nummer: u32,
        bericht: &[u8],
        zeile: &Protokollzeile,
        _sperre: &Sperre,
    ) -> Result<(), Fehler> {
        let ordner = self.lauf_ordner(nummer);
        atomar_schreiben(&ordner.join(RUECKWEG_BERICHT), bericht)?;
        atomar_schreiben(&ordner.join(RUECKWEG_PROTOKOLLZEILE), &zeile.bytes())
    }

    /// Restores the outputs of the last run that is not taken back and marks it `zurueckgerollt`.
    ///
    /// A finished run is refused when one of its files differs from the result it wrote. The run is set back to
    /// `begonnen` before the first file is restored, so a call that breaks off in between is repeated without that
    /// check.
    ///
    /// # Errors
    ///
    /// [`Fehler::GeaendertSeitApply`] when a file of a finished run differs from its result,
    /// [`Fehler::SchreibenFehlgeschlagen`] otherwise.
    pub fn zuruecknehmen(&mut self, _sperre: &Sperre) -> Result<Option<Vorzustand>, Fehler> {
        let Some(stelle) = self
            .laeufe
            .iter()
            .rposition(|l| l.zustand != Zustand::Zurueckgerollt)
        else {
            return Ok(None);
        };
        let lauf = self.laeufe[stelle].clone();
        if lauf.zustand == Zustand::Fertig {
            for d in &lauf.dateien {
                let heute = fs::read(&d.pfad).ok().map(|b| sha256_hex(&b));
                if heute.as_deref() != Some(d.nachher.as_str()) {
                    return Err(Fehler::GeaendertSeitApply);
                }
            }
        }
        self.zustand_setzen(stelle, Zustand::Begonnen)?;
        let mut ergebnis = Vec::with_capacity(lauf.dateien.len());
        for d in lauf.dateien.iter().rev() {
            if let Some(bytes) = &d.vorher {
                if let Some(eltern) = d.pfad.parent() {
                    fs::create_dir_all(eltern).map_err(|_| Fehler::SchreibenFehlgeschlagen)?;
                }
                atomar_schreiben(&d.pfad, bytes)?;
                ergebnis.push((d.pfad.clone(), Some(sha256_hex(bytes))));
            } else {
                match fs::remove_file(&d.pfad) {
                    Ok(()) => {}
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(_) => return Err(Fehler::SchreibenFehlgeschlagen),
                }
                ergebnis.push((d.pfad.clone(), None));
            }
        }
        // `remove_dir` removes a folder only when it is empty.
        for ordner in lauf.angelegt.iter().rev() {
            let _ = fs::remove_dir(ordner);
        }
        self.zustand_setzen(stelle, Zustand::Zurueckgerollt)?;
        ergebnis.reverse();
        Ok(Some(ergebnis))
    }
}

/// Writes the temporary file next to `pfad` and renames it over `pfad`.
fn ersetzen(
    neu: &Path,
    pfad: &Path,
    bytes: &[u8],
    rechte: Option<fs::Permissions>,
) -> std::io::Result<()> {
    let _ = fs::remove_file(neu);
    let mut optionen = fs::OpenOptions::new();
    optionen.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        optionen.mode(0o600);
    }
    let mut datei = optionen.open(neu)?;
    if let Some(r) = rechte {
        datei.set_permissions(r)?;
    }
    datei.write_all(bytes)?;
    datei.sync_all()?;
    drop(datei);
    fs::rename(neu, pfad)
}

/// Replaces a file whole or not at all: temporary file in the same folder, `fsync`, rename.
///
/// A new file is private (mode 0600 on Unix); a file that exists keeps its permissions.
///
/// # Errors
///
/// [`Fehler::SchreibenFehlgeschlagen`].
pub fn atomar_schreiben(pfad: &Path, bytes: &[u8]) -> Result<(), Fehler> {
    let Some(name) = pfad.file_name() else {
        return Err(Fehler::SchreibenFehlgeschlagen);
    };
    let ordner = pfad
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut neu_name = std::ffi::OsString::from(".");
    neu_name.push(name);
    neu_name.push(format!(".neu.{}", std::process::id()));
    let neu = ordner.join(neu_name);
    let rechte = fs::metadata(pfad).ok().map(|m| m.permissions());
    if ersetzen(&neu, pfad, bytes, rechte).is_err() {
        let _ = fs::remove_file(&neu);
        return Err(Fehler::SchreibenFehlgeschlagen);
    }
    #[cfg(unix)]
    {
        if let Ok(o) = fs::File::open(ordner) {
            let _ = o.sync_all();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(name: &str) -> PathBuf {
        let o =
            std::env::temp_dir().join(format!("uebergang-journal-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&o);
        fs::create_dir_all(&o).expect("create the scratch folder");
        o
    }

    fn lauf(nummer: u32, pfad: &Path, vorher: Option<&[u8]>, nachher: &[u8]) -> Lauf {
        Lauf {
            nummer,
            zustand: Zustand::Begonnen,
            dateien: vec![Datei {
                pfad: pfad.to_path_buf(),
                vorher: vorher.map(<[u8]>::to_vec),
                nachher: sha256_hex(nachher),
            }],
            angelegt: Vec::new(),
            einheiten: BTreeMap::from([("a.md".to_owned(), "1".repeat(64))]),
            manifest: BTreeMap::from([("a.md".to_owned(), "1".repeat(64))]),
        }
    }

    fn zeile(nummer: u32) -> Protokollzeile {
        Protokollzeile {
            schritt: crate::ausgabe::Schritt::Apply,
            lauf: nummer,
            klassen_sha256: None,
            regeln_sha256: None,
            stand_sha256: None,
            bericht_sha256: "0".repeat(64),
            einheiten: 1,
            befunde: 0,
        }
    }

    #[test]
    fn atomar_schreiben_ersetzt_ganz_und_hinterlaesst_nichts() {
        let o = ordner("atomar");
        let d = o.join("a.json");
        atomar_schreiben(&d, b"eins").expect("write");
        atomar_schreiben(&d, b"zwei").expect("replace");
        assert_eq!(fs::read(&d).expect("read"), b"zwei");
        let namen: Vec<_> = fs::read_dir(&o)
            .expect("list")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(namen.len(), 1, "no temporary file stays");
        assert!(atomar_schreiben(&o.join("fehlt").join("x"), b"x").is_err());
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    fn lauf_geht_durch_beginnen_lesen_zuruecknehmen() {
        let o = ordner("zyklus");
        let ziel = o.join("aus").join("r.json");
        let j = o.join("j");
        let mut journal = Journal::lesen(&j).expect("empty journal");
        assert_eq!(journal.zustand_text(), "keins");
        assert_eq!(journal.naechste_nummer(), 1);
        let sperre = journal.sperren().expect("lock");
        assert!(matches!(Journal::lesen(&j), Err(Fehler::JournalOffen)));
        assert!(matches!(journal.sperren(), Err(Fehler::JournalOffen)));
        let mut l = lauf(1, &ziel, None, b"neu");
        l.angelegt.push(o.join("aus"));
        journal.beginnen(l, &sperre).expect("begin");
        assert_eq!(journal.zustand_text(), "offen");
        fs::create_dir_all(o.join("aus")).expect("folder");
        atomar_schreiben(&ziel, b"neu").expect("write output");
        journal
            .abschliessen(&bericht_leer(), &zeile(1), &sperre)
            .expect("finish");
        drop(sperre);
        let gelesen = Journal::lesen(&j).expect("read again");
        assert_eq!(gelesen.zustand_text(), "fertig");
        assert_eq!(gelesen.laeufe.len(), 1);
        assert_eq!(gelesen.laeufe[0].zustand, Zustand::Fertig);
        assert_eq!(gelesen.laeufe[0].manifest, journal.laeufe[0].manifest);
        assert_eq!(gelesen.laeufe[0].dateien, journal.laeufe[0].dateien);
        assert!(gelesen.bericht_lesen(1).is_some());
        let mut journal = gelesen;
        let sperre = journal.sperren().expect("lock");
        let wieder = journal
            .zuruecknehmen(&sperre)
            .expect("roll back")
            .expect("a run");
        assert_eq!(wieder, vec![(ziel.clone(), None)]);
        assert!(!ziel.exists());
        assert!(
            !o.join("aus").exists(),
            "the folder the run created is removed"
        );
        assert_eq!(journal.zustand_text(), "zurueckgerollt");
        assert!(
            journal
                .zuruecknehmen(&sperre)
                .expect("nothing left")
                .is_none()
        );
        drop(sperre);
        let _ = fs::remove_dir_all(&o);
    }

    fn bericht_leer() -> Bericht {
        Bericht {
            lauf: 1,
            schritt: crate::ausgabe::Schritt::Apply,
            eingaben: [None, None, None],
            regeln_sha256: None,
            stand_sha256: None,
            einheiten: 1,
            je_klasse: BTreeMap::new(),
            je_herkunft: [0; 3],
            mit_kopfklasse: 0,
            mit_kunde: 0,
            befunde: BTreeMap::new(),
            ordner: Vec::new(),
            ordner_ohne_eintrag: 0,
            vault_gleich: None,
        }
    }

    #[test]
    fn zuruecknehmen_lehnt_eine_spaetere_aenderung_ab() {
        let o = ordner("spaeter");
        let ziel = o.join("r.json");
        fs::write(&ziel, b"alt").expect("old output");
        let j = o.join("j");
        let mut journal = Journal::lesen(&j).expect("journal");
        let sperre = journal.sperren().expect("lock");
        journal
            .beginnen(lauf(1, &ziel, Some(b"alt"), b"neu"), &sperre)
            .expect("begin");
        atomar_schreiben(&ziel, b"neu").expect("write output");
        journal
            .abschliessen(&bericht_leer(), &zeile(1), &sperre)
            .expect("finish");
        atomar_schreiben(&ziel, b"von Hand").expect("later change");
        assert!(matches!(
            journal.zuruecknehmen(&sperre),
            Err(Fehler::GeaendertSeitApply)
        ));
        assert_eq!(fs::read(&ziel).expect("read"), b"von Hand");
        atomar_schreiben(&ziel, b"neu").expect("undo the change");
        let wieder = journal
            .zuruecknehmen(&sperre)
            .expect("roll back")
            .expect("a run");
        assert_eq!(wieder, vec![(ziel.clone(), Some(sha256_hex(b"alt")))]);
        assert_eq!(fs::read(&ziel).expect("read"), b"alt");
        drop(sperre);
        let _ = fs::remove_dir_all(&o);
    }

    #[test]
    fn ein_abgebrochener_start_hinterlaesst_keinen_lauf() {
        let o = ordner("abbruch");
        let j = o.join("j");
        fs::create_dir_all(j.join("lauf-0001")).expect("folder");
        fs::write(j.join("lauf-0001").join("vorher-0"), b"x").expect("stale file");
        let journal = Journal::lesen(&j).expect("journal");
        assert_eq!(journal.laeufe, [] as [Lauf; 0]);
        assert_eq!(journal.zustand_text(), "keins");
        let _ = fs::remove_dir_all(&o);
    }
}
