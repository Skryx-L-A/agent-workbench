//! The level `%ProgramData%\agent-workbench` in a wrong state before the start (decision of the orchestrator, 01.12.2026: every
//! user of the level wants no reparse point and the owner the administrators or `SYSTEM`, fail closed). Tests of the Windows VM,
//! ignored by default: they change `%ProgramData%` and need an elevated token and a machine without the level, so they run only
//! in a clone that is thrown away, with `cargo test -p halter --test ebene_windows -- --ignored --test-threads=1`. The start runs
//! through `start_windows::starten` with the real system and the own account as the service account; step 0 and the pipe stay out.
//! Each test removes what it made.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use halter::code::Startfehler;
use halter::start_windows::{self, Echt, Orte};

/// Both tests change the same level; they never run at the same time.
static EBENE: Mutex<()> = Mutex::new(());

/// `%ProgramData%` and the level below it. The machine must run the test elevated and must not have the level yet.
fn vorbedingung() -> (PathBuf, Orte) {
    assert!(
        winsys::erhoeht().expect("token"),
        "the test needs an elevated token"
    );
    let programmdaten = winsys::programmdaten().expect("ProgramData");
    let orte = Orte::unter(&programmdaten);
    assert!(
        std::fs::symlink_metadata(&orte.eltern).is_err(),
        "the level must not exist before the test (only in a VM clone)"
    );
    (programmdaten, orte)
}

fn junction(link: &Path, ziel: &Path) {
    let st = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(ziel)
        .status()
        .expect("mklink");
    assert!(st.success(), "mklink /J");
}

/// The level is a junction to a folder of the person with a folder `halter` in it: the holder does not start, `halter.konfig`
/// (78), and the check of the level is the one that refuses (`Umgelenkt`).
#[test]
#[ignore = "Windows VM: changes %ProgramData%, needs an elevated token and no level"]
fn ebene_als_junction_startet_nicht() {
    let _sperre = EBENE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_, orte) = vorbedingung();
    let ziel = std::env::temp_dir().join(format!("wb-ebene-ziel-{}", std::process::id()));
    std::fs::create_dir_all(ziel.join("halter")).expect("folder of the person");
    junction(&orte.eltern, &ziel);
    let urteil = winsys::eltern_oeffnen(&orte.eltern).err();
    let start = start_windows::starten(&Echt, &orte).err();
    // the link goes first, its target after it
    std::fs::remove_dir(&orte.eltern).expect("remove the junction");
    std::fs::remove_dir_all(&ziel).expect("remove the folder of the person");
    assert_eq!(urteil, Some(winsys::Fehler::Umgelenkt));
    assert_eq!(start, Some(Startfehler::Konfig));
    assert_eq!(Startfehler::Konfig.teile().0, 78);
    assert_eq!(Startfehler::Konfig.teile().1, "halter.konfig");
}

/// The level passes, but `halter\` was made before by the person (own owner, not the administrators or `SYSTEM`): the holder
/// does not start, `halter.konfig` (78), and the check of `halter\` is the one that refuses (`Fremd`).
#[test]
#[ignore = "Windows VM: changes %ProgramData%, needs an elevated token and no level"]
fn fremder_halterordner_startet_nicht() {
    let _sperre = EBENE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (_, orte) = vorbedingung();
    std::fs::create_dir(&orte.eltern).expect("level");
    let ebene = winsys::eltern_oeffnen(&orte.eltern).map(drop);
    let angelegt = winsys::eigen_anlegen(&orte.halter, winsys::Art::Ordner).map(drop);
    let eigen = winsys::eigene_sid().expect("own SID");
    let urteil = winsys::verwaltet_oeffnen(&orte.halter, winsys::Art::Ordner, &eigen)
        .map(drop)
        .err();
    let start = start_windows::starten(&Echt, &orte).err();
    std::fs::remove_dir_all(&orte.eltern).expect("remove the level");
    assert_eq!(ebene, Ok(()), "the level itself must pass");
    assert_eq!(angelegt, Ok(()));
    assert_eq!(urteil, Some(winsys::Fehler::Fremd));
    assert_eq!(start, Some(Startfehler::Konfig));
}
