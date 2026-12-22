//! The opening of the rule file against real files in an own folder: a regular file is read, a link and a folder are not, and a
//! named pipe neither blocks nor counts as a file.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use datentor::Vorgabe;
use uebergang::klassen::Klassen;
use wissensquellen::RegelStand;

fn klassen() -> Klassen {
    let namen = ["oeffentlich", "intern"].map(str::to_owned).to_vec();
    let v = Vorgabe::neu(namen, None, Vec::new(), Vec::new(), Vec::new()).expect("settings");
    Klassen::aus_vorgabe(&v)
}

const REGELN: &str = r#"{"fassung": 1, "klassen_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
 "vorgabe": "intern", "altklassen": {"PUBLIC": "oeffentlich", "INTERNAL": "intern", "CONFIDENTIAL": "intern",
 "CUSTOMER": "intern"}, "altkunden": {}, "ordner": {}}"#;

#[test]
fn nur_eine_regulaere_datei_wird_gelesen() {
    let ordner = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("wq-regeldatei-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ordner);
    fs::create_dir_all(&ordner).expect("own folder");
    let k = klassen();
    let datei = ordner.join("regeln.json");
    fs::write(&datei, REGELN).expect("file");
    assert!(matches!(
        RegelStand::aus_datei(&datei, &k),
        RegelStand::Gelesen(_)
    ));

    // The link leads to the valid file and is still not followed.
    let link = ordner.join("link.json");
    symlink(&datei, &link).expect("link");
    assert_eq!(RegelStand::aus_datei(&link, &k), RegelStand::Fehlt);
    assert_eq!(RegelStand::aus_datei(&ordner, &k), RegelStand::Fehlt);
    assert_eq!(
        RegelStand::aus_datei(&ordner.join("fehlt.json"), &k),
        RegelStand::Fehlt
    );

    // A pipe without a writer blocks a plain open for ever.
    let rohr = ordner.join("rohr.json");
    let gut = Command::new("mkfifo")
        .arg(&rohr)
        .status()
        .expect("mkfifo starts");
    assert!(gut.success());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || tx.send(RegelStand::aus_datei(&rohr, &klassen())));
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(20)),
        Ok(RegelStand::Fehlt)
    );
    fs::remove_dir_all(&ordner).expect("own folder removed");
}
