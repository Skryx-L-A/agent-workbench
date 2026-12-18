//! DI2 point 1 under Windows (decision of the orchestrator, 16.12.2026): the service makes a missing socket folder itself, as the
//! person, and never repairs an entry that is there.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{
    FILE_FLAG_BACKUP_SEMANTICS, READ_CONTROL, Sicherheit, eigene_sid, liste_nur_eigen,
    ordner_oeffnen, sicherheit_lesen, socket_ordner_anlegen_fuer,
};
use crate::fehler::StartFehler;

/// `S-1-5-32-545` (`BUILTIN\Users`) in its binary form.
const USERS: [u8; 16] = [1, 2, 0, 0, 0, 0, 0, 5, 32, 0, 0, 0, 33, 2, 0, 0];

/// A folder of its own below the temporary folder of the person, removed at the end.
struct Probe(PathBuf);

impl Probe {
    fn neu(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("wb-so-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir(&p).expect("folder");
        Self(p)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn art(f: &StartFehler) -> (i32, &str) {
    (f.code, f.text.as_str())
}

/// The check of DI2 alone, as for a folder that is not the one of a start file.
fn pruefen(ordner: &Path) -> Result<(), StartFehler> {
    ordner_oeffnen(ordner, 0).map(drop)
}

/// Owner and list of the folder `ordner`, read at its handle.
fn liste(ordner: &Path) -> Sicherheit {
    let griff = OpenOptions::new()
        .access_mode(READ_CONTROL)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(ordner)
        .expect("open");
    sicherheit_lesen(&griff).expect("list")
}

#[test]
fn ein_fehlender_ordner_wird_als_die_person_angelegt() {
    let w = Probe::neu("fehlt");
    let o = w.0.join("sockets");
    socket_ordner_anlegen_fuer(&o, Some(&o)).expect("made");
    assert!(o.is_dir());
    let s = liste(&o);
    let eigen = eigene_sid().expect("own SID");
    assert_eq!(s.besitzer.as_deref(), Some(eigen.as_slice()), "owner");
    assert!(s.geschuetzt, "protected");
    assert!(liste_nur_eigen(&s, &eigen), "only the person and SYSTEM");
    // the normal check of DI2 passes on the new folder
    pruefen(&o).expect("check");
    // a second start finds the folder and leaves it
    socket_ordner_anlegen_fuer(&o, Some(&o)).expect("there");
    pruefen(&o).expect("check");
}

#[test]
fn nur_der_ordner_der_startdatei_wird_angelegt() {
    let w = Probe::neu("andere");
    let o = w.0.join("bestand");
    socket_ordner_anlegen_fuer(&o, None).expect("nothing");
    socket_ordner_anlegen_fuer(&o, Some(&w.0.join("sockets"))).expect("nothing");
    assert!(!o.exists());
    assert_eq!(pruefen(&o).err().map(|f| f.code), Some(3));
}

#[test]
fn eine_datei_am_pfad_bleibt_und_der_start_endet_mit_3() {
    let w = Probe::neu("datei");
    let o = w.0.join("sockets");
    fs::write(&o, b"bleibt").expect("file");
    socket_ordner_anlegen_fuer(&o, Some(&o)).expect("left");
    assert_eq!(fs::read(&o).expect("read"), b"bleibt");
    let f = pruefen(&o).expect_err("no folder");
    assert_eq!(art(&f), (3, "Ordner des Sockets ist kein Ordner"));
}

#[test]
fn ein_offener_ordner_wird_nicht_repariert() {
    let w = Probe::neu("offen");
    let o = w.0.join("sockets");
    socket_ordner_anlegen_fuer(&o, Some(&o)).expect("made");
    let gewaehrt = Command::new("icacls")
        .arg(&o)
        .args(["/grant", "*S-1-5-32-545:(RX)"])
        .output()
        .expect("icacls");
    assert!(gewaehrt.status.success());
    socket_ordner_anlegen_fuer(&o, Some(&o)).expect("left");
    assert_eq!(pruefen(&o).err().map(|f| f.code), Some(3));
    // the entry of `Users` is still there: nothing was repaired
    let s = liste(&o);
    assert!(
        s.eintraege
            .as_ref()
            .is_some_and(|l| l.iter().any(|e| e.sid.as_deref() == Some(USERS.as_slice())))
    );
}

#[test]
fn ein_fehlender_elternordner_ist_exit_3_mit_code() {
    let w = Probe::neu("eltern");
    let o = w.0.join("fehlt").join("sockets");
    let f = socket_ordner_anlegen_fuer(&o, Some(&o)).expect_err("no parent");
    assert_eq!(
        art(&f),
        (
            3,
            "Ordner des Sockets nicht anlegbar: socket_ordner.eltern_fehlt"
        )
    );
    assert!(!o.exists());
}

#[test]
fn ein_pfad_ohne_laufwerk_ist_exit_3_mit_code() {
    let o = Path::new("sockets-ohne-laufwerk");
    let f = socket_ordner_anlegen_fuer(o, Some(o)).expect_err("form");
    assert_eq!(
        art(&f),
        (3, "Ordner des Sockets nicht anlegbar: socket_ordner.form")
    );
    assert!(!o.exists());
}
