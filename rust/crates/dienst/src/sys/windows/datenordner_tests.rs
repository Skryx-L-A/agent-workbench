//! The data folders of the person under Windows (decision of the orchestrator, 16.12.2026): a missing folder of `lauf.json` is
//! made as the person with the list its reader asks for; a folder that is there is never changed; a reparse point or another entry
//! at the path makes nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{DATENORDNER, DATENORDNER_ANGELEGT, datenordner_anlegen_in, datenordner_pfade};
use crate::arbeitskopie::DATENORDNER_UNSICHER;

/// A folder of its own below the temporary folder of the person, removed at the end.
struct Probe(PathBuf);

impl Probe {
    fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("wb-dn-{name}-{}", std::process::id()));
        let _ = Command::new("icacls")
            .arg(&p)
            .args(["/reset", "/t", "/c", "/q"])
            .output();
        let _ = fs::remove_dir_all(&p);
        fs::create_dir(&p).expect("folder");
        Self(p)
    }

    /// The common parent below the probe and the six data folders in it, in the order of [`DATENORDNER`].
    fn ordner(&self) -> (PathBuf, Vec<PathBuf>) {
        let eltern = self.0.join("agent-workbench");
        let pfade = DATENORDNER.iter().map(|k| eltern.join(k)).collect();
        (eltern, pfade)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = Command::new("icacls")
            .arg(&self.0)
            .args(["/reset", "/t", "/c", "/q"])
            .output();
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The check of the readers: `winsys::eigen_oeffnen` with `Art::Ordner` (the reader of `zustand` and `gespraeche` in `lauf`;
/// the strictest of all readers, the own user as owner and alone in a protected list).
fn eigen(p: &Path) -> bool {
    winsys::eigen_oeffnen(p, winsys::Art::Ordner, true).is_ok()
}

fn deskriptor(p: &Path) -> winsys::Deskriptor {
    let griff = winsys::ungefolgt_oeffnen(p, winsys::Art::Ordner).expect("open");
    winsys::deskriptor(&griff).expect("list")
}

#[test]
fn die_pfade_kommen_aus_den_sechs_schluesseln_von_lauf_json() {
    let roh = br#"{"fassung":1,"einstellungen":"C:\\w\\e.json","vault":"C:\\w\\vault","zustand":"C:\\w\\zustand",
        "laufzeit":"C:\\w\\laufzeit","sitzungen":"C:\\w\\sitzungen","gespraeche":"C:\\w\\gespraeche","heim":"C:\\h"}"#;
    let pfade = datenordner_pfade(roh).expect("paths");
    assert_eq!(
        pfade,
        [
            r"C:\w\vault",
            r"C:\w\zustand",
            r"C:\w\laufzeit",
            r"C:\w\sitzungen",
            r"C:\w\gespraeche",
            r"C:\h"
        ]
        .map(PathBuf::from)
    );
    // a missing key or a key without text: nothing
    assert_eq!(datenordner_pfade(br#"{"vault":"C:\\w\\vault"}"#), None);
    assert_eq!(datenordner_pfade(b"{"), None);
}

#[test]
fn jeder_neue_ordner_besteht_die_pruefung_seines_lesers() {
    let o = Probe::neu("neu");
    let (eltern, pfade) = o.ordner();
    assert_eq!(datenordner_anlegen_in(&pfade, Some(&eltern)), Ok(true));
    let ich = winsys::eigene_sid().expect("own SID");
    for p in std::iter::once(&eltern).chain(&pfade) {
        assert!(eigen(p), "{}", p.display());
        let d = deskriptor(p);
        assert_eq!(d.besitzer, ich, "owner");
        assert!(d.geschuetzt, "{}", p.display());
        assert_eq!(d.eintraege.len(), 1, "{}", p.display());
        assert_eq!(d.eintraege[0].sid, ich, "the own user alone");
        assert!(d.eintraege[0].erlaubt);
    }
    // counter check: a second start finds every folder and makes nothing
    assert_eq!(datenordner_anlegen_in(&pfade, Some(&eltern)), Ok(false));
}

#[test]
fn ein_vorhandener_ordner_mit_fremder_liste_bleibt_unberuehrt() {
    let o = Probe::neu("fremd");
    let (eltern, pfade) = o.ordner();
    fs::create_dir(&eltern).expect("parent");
    // `zustand` is there with the inherited list of the temporary folder, not the list of its reader
    fs::create_dir(&pfade[1]).expect("zustand");
    let vorher = deskriptor(&pfade[1]);
    assert!(!eigen(&pfade[1]), "the inherited list is no own list");
    assert_eq!(datenordner_anlegen_in(&pfade, Some(&eltern)), Ok(true));
    assert_eq!(deskriptor(&pfade[1]), vorher, "unchanged");
    assert!(!eigen(&pfade[1]), "fail closed stays");
    // counter check: the other folders were made with the list of their reader
    assert!(eigen(&pfade[0]) && eigen(&pfade[2]));
}

#[test]
fn ein_reparse_punkt_am_pfad_legt_nichts_an() {
    let o = Probe::neu("link");
    let (eltern, pfade) = o.ordner();
    fs::create_dir(&eltern).expect("parent");
    let anderswo = o.0.join("anderswo");
    fs::create_dir(&anderswo).expect("target");
    // a junction needs no privilege
    let aus = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&pfade[0])
        .arg(&anderswo)
        .output()
        .expect("mklink");
    assert!(aus.status.success(), "mklink");
    assert_eq!(
        datenordner_anlegen_in(&pfade, Some(&eltern)),
        Err(DATENORDNER_UNSICHER)
    );
    // nothing made: neither behind the junction nor the folders after it
    assert_eq!(fs::read_dir(&anderswo).expect("target").count(), 0);
    for p in &pfade[1..] {
        assert!(fs::symlink_metadata(p).is_err(), "{}", p.display());
    }
    // counter check: without the junction every folder is made
    fs::remove_dir(&pfade[0]).expect("remove the junction");
    assert_eq!(datenordner_anlegen_in(&pfade, Some(&eltern)), Ok(true));
}

#[test]
fn eine_datei_am_pfad_legt_nichts_an() {
    let o = Probe::neu("datei");
    let (eltern, pfade) = o.ordner();
    fs::create_dir(&eltern).expect("parent");
    fs::write(&pfade[0], b"x").expect("file");
    assert_eq!(
        datenordner_anlegen_in(&pfade, Some(&eltern)),
        Err(DATENORDNER_UNSICHER)
    );
    assert_eq!(fs::read(&pfade[0]).expect("read"), b"x");
    assert!(fs::symlink_metadata(&pfade[1]).is_err());
}

#[test]
fn der_elternordner_nur_wenn_ein_ordner_direkt_darunter_liegt() {
    let o = Probe::neu("eltern");
    let (eltern, _) = o.ordner();
    let woanders: Vec<PathBuf> = DATENORDNER.iter().map(|k| o.0.join(k)).collect();
    assert_eq!(datenordner_anlegen_in(&woanders, Some(&eltern)), Ok(true));
    assert!(fs::symlink_metadata(&eltern).is_err(), "no parent made");
    assert!(woanders.iter().all(|p| eigen(p)));
}

#[test]
fn die_zeile_nennt_keine_pfade() {
    assert_eq!(DATENORDNER_ANGELEGT, b"wb-dienst: datenordner_angelegt\n");
}
