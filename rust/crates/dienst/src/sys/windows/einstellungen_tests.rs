//! Point 2c under Windows (decision of the orchestrator, 16.12.2026): a missing settings file is made once at the start, as the
//! person, from `vorgabe.json` of the run folder of the person; an entry at the path is never written over.

use std::cell::Cell;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::windows::fs::symlink_file;
use std::path::{Path, PathBuf};
use std::process::Command;

use regelebenen::Stand;

use serde_json::Value;

use super::arbeitskopie::{Vorgabe, anwenden_mit_vorgabe, route_lokal_nachziehen, umbenennen_echt};
use super::{
    EINSTELLUNGEN_ANGELEGT, ROUTE_NACHGEZOGEN, datei_anlegen_eigen, datei_liste_gut, eigene_sid,
    ordner_anlegen_eigen, sicherheit_lesen, verwaltet_lesen,
};
use crate::arbeitskopie::fall::{kanonisch, stand_wie_vorfuehrung};
use crate::arbeitskopie::{DATEI_UNSICHER, VORGABE_UNLESBAR};

/// A folder of the test below `TEMP` with the own user as owner and the list of the own user alone; removed on drop.
struct Probe(PathBuf);

impl Probe {
    fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("wb-einst-{name}-{}", std::process::id()));
        let _ = Command::new("icacls")
            .arg(&p)
            .args(["/reset", "/t", "/c", "/q"])
            .output();
        let _ = fs::remove_dir_all(&p);
        ordner_anlegen_eigen(&p).expect("folder");
        Self(p)
    }

    fn ziel(&self) -> PathBuf {
        self.0.join("einstellungen.json")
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

fn icacls(p: &Path, a: &[&str]) {
    let aus = Command::new("icacls")
        .arg(p)
        .args(a.iter().map(OsStr::new))
        .output()
        .expect("icacls");
    assert!(aus.status.success(), "icacls {a:?}");
}

fn text(p: &Path) -> &str {
    p.to_str().expect("utf8")
}

/// The working copy with the source `vorgabe` and the stand of the demonstration file, under which the canonical bytes stay as they
/// are.
fn anwenden(ziel: &Path, vorgabe: &Vorgabe<'_>) -> Result<bool, &'static str> {
    let stand: Stand = stand_wie_vorfuehrung();
    anwenden_mit_vorgabe(text(ziel), &stand, None, &umbenennen_echt, Some(vorgabe))
}

#[test]
fn eine_fehlende_datei_wird_angelegt_und_besteht_die_eigene_pruefung() {
    let o = Probe::neu("fehlt");
    let ziel = o.ziel();
    let gefragt = Cell::new(0);
    let quelle = || -> Result<Vec<u8>, &'static str> {
        gefragt.set(gefragt.get() + 1);
        Ok(kanonisch())
    };
    assert_eq!(anwenden(&ziel, &quelle), Ok(false));
    assert_eq!(gefragt.get(), 1);
    // byte-equal to the source, and the file passes the check of every start: owner the person, only the person in the list
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
    let s = sicherheit_lesen(&File::open(&ziel).expect("open")).expect("list");
    let eigen = eigene_sid().expect("own SID");
    assert_eq!(s.besitzer.as_deref(), Some(eigen.as_slice()), "owner");
    assert!(datei_liste_gut(&s, &eigen), "the list of a file");
    // a second start reads the file and makes nothing; it asks the source once more only for the route `lokal` (point 6), which
    // is the same, so the file stays as it is
    assert_eq!(anwenden(&ziel, &quelle), Ok(false));
    assert_eq!(gefragt.get(), 2);
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
}

#[test]
fn eine_vorhandene_datei_bleibt_byte_gleich() {
    let o = Probe::neu("da");
    let ziel = o.ziel();
    datei_anlegen_eigen(&ziel, &kanonisch()).expect("file");
    let gefragt = Cell::new(0);
    let quelle = || -> Result<Vec<u8>, &'static str> {
        gefragt.set(gefragt.get() + 1);
        Ok(b"{\"fassung\": 2}".to_vec())
    };
    assert_eq!(anwenden(&ziel, &quelle), Ok(false));
    // the source is asked only for the route `lokal` (point 6); a source that is no settings file changes nothing
    assert_eq!(gefragt.get(), 1);
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
}

#[test]
fn eine_vorgabe_mit_falschem_besitzer_legt_nichts_an() {
    let o = Probe::neu("besitzer");
    let ziel = o.ziel();
    // a `vorgabe.json` of the person itself, not of the administrators
    let vorgabe = o.0.join("vorgabe.json");
    datei_anlegen_eigen(&vorgabe, &kanonisch()).expect("file");
    let sid = winsys::eigene_sid().expect("own SID");
    assert_eq!(verwaltet_lesen(&vorgabe, &sid), Err(VORGABE_UNLESBAR));
    let quelle = || verwaltet_lesen(&vorgabe, &sid);
    assert_eq!(anwenden(&ziel, &quelle), Err(VORGABE_UNLESBAR));
    assert!(!ziel.exists(), "nothing made");
    // a source that fails for any reason makes nothing either
    let fehlt = || verwaltet_lesen(&o.0.join("keine.json"), &sid);
    assert_eq!(anwenden(&ziel, &fehlt), Err(VORGABE_UNLESBAR));
    assert!(!ziel.exists(), "nothing made");
}

#[test]
fn ein_reparse_punkt_am_ziel_legt_nichts_an() {
    let o = Probe::neu("link");
    let ziel = o.ziel();
    let anderswo = o.0.join("anderswo.json");
    datei_anlegen_eigen(&anderswo, &kanonisch()).expect("file");
    symlink_file(&anderswo, &ziel).expect("link");
    let gefragt = Cell::new(0);
    let quelle = || -> Result<Vec<u8>, &'static str> {
        gefragt.set(gefragt.get() + 1);
        Ok(kanonisch())
    };
    assert_eq!(anwenden(&ziel, &quelle), Err(DATEI_UNSICHER));
    assert_eq!(gefragt.get(), 0);
    assert!(
        fs::symlink_metadata(&ziel)
            .expect("there")
            .file_type()
            .is_symlink(),
        "the link stays"
    );
    // a dangling link is no missing file either
    fs::remove_file(&anderswo).expect("remove");
    assert_eq!(anwenden(&ziel, &quelle), Err(DATEI_UNSICHER));
    assert_eq!(gefragt.get(), 0);
}

#[test]
fn eine_vorgabe_der_administratoren_wird_gelesen() {
    // the list of the package: owner the administrators, `(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<person>)` (needs an elevated token,
    // as the other cases with `/setowner`)
    let o = Probe::neu("vorgabe");
    let vorgabe = o.0.join("vorgabe.json");
    datei_anlegen_eigen(&vorgabe, &kanonisch()).expect("file");
    let sid = winsys::eigene_sid().expect("own SID");
    let person = format!("*{}:(R)", sid.text());
    // `/grant:r` replaces the full access of the person from the making with reading
    icacls(
        &vorgabe,
        &[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:(F)",
            "*S-1-5-18:(F)",
            &person,
        ],
    );
    icacls(&vorgabe, &["/setowner", "*S-1-5-32-544"]);
    assert_eq!(verwaltet_lesen(&vorgabe, &sid), Ok(kanonisch()));
    // the person may write: refused
    icacls(&vorgabe, &["/grant:r", &format!("*{}:(M)", sid.text())]);
    assert_eq!(verwaltet_lesen(&vorgabe, &sid), Err(VORGABE_UNLESBAR));
}

#[test]
fn die_zeile_nennt_weder_pfad_noch_inhalt() {
    assert_eq!(
        EINSTELLUNGEN_ANGELEGT,
        b"wb-dienst: einstellungen_angelegt\n"
    );
    assert_eq!(
        ROUTE_NACHGEZOGEN,
        b"wb-dienst: einstellungen_route_nachgezogen\n"
    );
}

// Point 6 under Windows (decision of the orchestrator, 16.12.2026): the route `lokal` of the working copy is brought to the default.

/// `roh` with the change `aendern` of its routes, in the bytes of the loader (RFC 8785 and a line feed); the result must be a valid
/// settings file, so that a case never passes on an invalid default.
fn mit_routen(roh: &[u8], aendern: impl FnOnce(&mut Vec<Value>)) -> Vec<u8> {
    let mut wert: Value = serde_json::from_slice(roh).expect("JSON");
    aendern(wert["routen"].as_array_mut().expect("routes"));
    let mut text = formate::kette::kanonisch(&wert).expect("canonical");
    text.push('\n');
    assert!(einstellungen::lesen(text.as_bytes()).is_ok(), "valid");
    text.into_bytes()
}

fn lokal(routen: &mut [Value]) -> &mut Value {
    routen
        .iter_mut()
        .find(|r| r["schluessel"] == "lokal")
        .expect("the route lokal")
}

/// The default of the IT with a new target and model of the route `lokal`.
fn vorgabe_neu() -> Vec<u8> {
    mit_routen(&kanonisch(), |r| {
        let l = lokal(r);
        l["ziel"] = Value::from("http://127.0.0.1:11435/v1");
        l["modell"] = Value::from("qwen3:14b");
    })
}

#[test]
fn eine_abweichende_route_lokal_wird_nachgezogen_und_der_rest_bleibt() {
    let o = Probe::neu("route");
    let ziel = o.ziel();
    datei_anlegen_eigen(&ziel, &kanonisch()).expect("file");
    let vorgabe = vorgabe_neu();
    assert_ne!(vorgabe, kanonisch());
    let quelle = || -> Result<Vec<u8>, &'static str> { Ok(vorgabe.clone()) };
    assert!(anwenden(&ziel, &quelle).is_ok());
    // only `ziel` and `modell` of `lokal` changed: the file is the old one with these two values, byte for byte
    let jetzt = fs::read(&ziel).expect("read");
    assert_eq!(jetzt, vorgabe);
    let alt: Value = serde_json::from_slice(&kanonisch()).expect("JSON");
    let neu: Value = serde_json::from_slice(&jetzt).expect("JSON");
    let ohne_lokal = |w: &Value| -> Vec<Value> {
        w["routen"]
            .as_array()
            .expect("routes")
            .iter()
            .filter(|r| r["schluessel"] != "lokal")
            .cloned()
            .collect()
    };
    assert_eq!(ohne_lokal(&neu), ohne_lokal(&alt));
    let mut mit_alten_routen = neu.clone();
    mit_alten_routen["routen"] = alt["routen"].clone();
    assert_eq!(
        mit_alten_routen, alt,
        "every key besides the routes is the same"
    );
    // the new file passes the check of every start: owner the person, the list of the person alone
    let s = sicherheit_lesen(&File::open(&ziel).expect("open")).expect("list");
    let eigen = eigene_sid().expect("own SID");
    assert_eq!(s.besitzer.as_deref(), Some(eigen.as_slice()), "owner");
    assert!(datei_liste_gut(&s, &eigen), "the list of a file");
    // no side file stays in the folder
    let namen: Vec<_> = fs::read_dir(&o.0)
        .expect("folder")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(namen, [OsStr::new("einstellungen.json").to_owned()]);
    // counter check: a second start finds nothing to bring over
    assert_eq!(route_lokal_nachziehen(&jetzt, &vorgabe), None);
}

#[test]
fn eine_gleiche_route_lokal_laesst_die_datei_unberuehrt() {
    let o = Probe::neu("gleich");
    let ziel = o.ziel();
    datei_anlegen_eigen(&ziel, &kanonisch()).expect("file");
    let vorher = fs::metadata(&ziel).expect("meta").modified().expect("time");
    let quelle = || -> Result<Vec<u8>, &'static str> { Ok(kanonisch()) };
    assert_eq!(route_lokal_nachziehen(&kanonisch(), &kanonisch()), None);
    assert_eq!(anwenden(&ziel, &quelle), Ok(false));
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
    assert_eq!(
        fs::metadata(&ziel).expect("meta").modified().expect("time"),
        vorher
    );
    // counter check: the same file with another default is brought over
    assert!(route_lokal_nachziehen(&kanonisch(), &vorgabe_neu()).is_some());
}

#[test]
fn eine_abweichung_in_einer_anderen_route_schreibt_nichts() {
    let o = Probe::neu("andere");
    let ziel = o.ziel();
    datei_anlegen_eigen(&ziel, &kanonisch()).expect("file");
    // `lokal` differs, and the default fixes a model in another route that the file does not keep
    let vorgabe = mit_routen(&vorgabe_neu(), |r| {
        let andere = r
            .iter_mut()
            .find(|x| x["schluessel"] != "lokal")
            .expect("another route");
        andere["modell"] = Value::from("anders:1b");
    });
    assert_eq!(route_lokal_nachziehen(&kanonisch(), &vorgabe), None);
    let quelle = || -> Result<Vec<u8>, &'static str> { Ok(vorgabe.clone()) };
    assert_eq!(anwenden(&ziel, &quelle), Ok(false));
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
    // counter check: without the other difference the same `lokal` is brought over
    assert!(route_lokal_nachziehen(&kanonisch(), &vorgabe_neu()).is_some());
}

#[test]
fn eine_fremde_liste_der_alten_datei_schreibt_nichts() {
    let o = Probe::neu("fremd");
    let ziel = o.ziel();
    datei_anlegen_eigen(&ziel, &kanonisch()).expect("file");
    icacls(&ziel, &["/grant", "*S-1-5-32-545:(R)"]);
    let gefragt = Cell::new(0);
    let vorgabe = vorgabe_neu();
    let quelle = || -> Result<Vec<u8>, &'static str> {
        gefragt.set(gefragt.get() + 1);
        Ok(vorgabe.clone())
    };
    assert_eq!(anwenden(&ziel, &quelle), Err(DATEI_UNSICHER));
    assert_eq!(gefragt.get(), 0, "the check of the old file comes first");
    icacls(&ziel, &["/remove:g", "*S-1-5-32-545"]);
    assert_eq!(fs::read(&ziel).expect("read"), kanonisch());
    // counter check: with the list of the person alone again it is brought over
    assert!(anwenden(&ziel, &quelle).is_ok());
    assert_eq!(fs::read(&ziel).expect("read"), vorgabe);
}

#[test]
fn ohne_route_lokal_in_der_vorgabe_aendert_sich_nichts() {
    // without the route and without every reference to it (the customers name the routes they allow)
    let mut wert: Value = serde_json::from_slice(&kanonisch()).expect("JSON");
    wert["routen"]
        .as_array_mut()
        .expect("routes")
        .retain(|x| x["schluessel"] != "lokal");
    for kunde in wert["kunden"].as_array_mut().into_iter().flatten() {
        for feld in ["erlaubt", "verboten"] {
            if let Some(liste) = kunde[feld].as_array_mut() {
                liste.retain(|x| x != "lokal");
            }
        }
    }
    let mut text = formate::kette::kanonisch(&wert).expect("canonical");
    text.push('\n');
    assert!(einstellungen::lesen(text.as_bytes()).is_ok(), "valid");
    let ohne = text.into_bytes();
    assert_eq!(route_lokal_nachziehen(&kanonisch(), &ohne), None);
    // a file that struck the route `lokal` gets none
    assert_eq!(route_lokal_nachziehen(&ohne, &vorgabe_neu()), None);
    // an unreadable default changes nothing either
    assert_eq!(route_lokal_nachziehen(&kanonisch(), b"{"), None);
}
