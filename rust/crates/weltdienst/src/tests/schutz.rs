//! The checks on the open descriptor (A25): mode, link, owner, kind, broken content, content that differs from the
//! history.

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use super::{Testordner, ablage_code, mensch, neu, reiche_welt, tun};
use crate::{AblageCode, Weltdienst};

/// A closed store with a few tickets.
fn geschlossen() -> Testordner {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    reiche_welt(&mut d);
    drop(d);
    t
}

fn modus(t: &Testordner, rel: &str, m: u32) {
    fs::set_permissions(t.welt().join(rel), Permissions::from_mode(m)).expect("mode is set");
}

#[test]
fn a_wrong_mode_of_a_file_or_a_folder_is_refused() {
    let t = geschlossen();
    for (rel, falsch, richtig) in [
        ("welt.json", 0o644, 0o600),
        ("tickets/t1.json", 0o640, 0o600),
        ("verlauf.jsonl", 0o604, 0o600),
        ("tickets", 0o755, 0o700),
        ("", 0o750, 0o700),
    ] {
        modus(&t, rel, falsch);
        assert_eq!(
            ablage_code(t.oeffnen()),
            AblageCode::Modus,
            "mode {falsch:o} of '{rel}'"
        );
        modus(&t, rel, richtig);
    }
    t.oeffnen().expect("world opens with the right modes");
}

#[test]
fn a_link_is_refused() {
    let t = geschlossen();
    // A file replaced by a link to a good copy of itself.
    let datei = t.welt().join("tickets/t1.json");
    let kopie = t.pfad().join("t1-kopie.json");
    fs::copy(&datei, &kopie).expect("copy");
    fs::set_permissions(&kopie, Permissions::from_mode(0o600)).expect("mode of the copy");
    fs::remove_file(&datei).expect("file is removed");
    symlink(&kopie, &datei).expect("link");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Verknuepfung);
    fs::remove_file(&datei).expect("link is removed");
    fs::rename(&kopie, &datei).expect("file is back");
    t.oeffnen().expect("world opens again");
    // A folder replaced by a link.
    let ordner = t.welt().join("fragen");
    let woanders = t.pfad().join("fragen-woanders");
    fs::rename(&ordner, &woanders).expect("folder is moved");
    symlink(&woanders, &ordner).expect("link");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Verknuepfung);
    // The store folder itself as a link.
    fs::remove_file(&ordner).expect("link is removed");
    fs::rename(&woanders, &ordner).expect("folder is back");
    let verweis = t.pfad().join("welt-verweis");
    symlink(t.welt(), &verweis).expect("link");
    let ergebnis = Weltdienst::oeffnen(t.pfad(), &verweis, t.eigner());
    assert_eq!(ablage_code(ergebnis), AblageCode::Verknuepfung);
}

#[test]
fn another_owner_is_refused() {
    let t = geschlossen();
    let fremd = t.eigner().wrapping_add(1);
    // The root belongs to the test account. For another service account it is a parent of another user, unless
    // the test runs as root: then the root passes and the store folder is of another owner. The rule of the store
    // for every owner is tested without the file system in `eltern::the_rules_decide_by_owner_and_mode`.
    let erwartet = if t.eigner() == 0 {
        AblageCode::Eigner
    } else {
        AblageCode::Eltern
    };
    assert_eq!(
        ablage_code(Weltdienst::oeffnen(t.pfad(), &t.welt(), fremd)),
        erwartet
    );
    let neu_ordner = t.pfad().join("neu");
    let anlegen = Weltdienst::anlegen(t.pfad(), &neu_ordner, fremd, "w1", "Welt", "lena", "haupt");
    assert_eq!(ablage_code(anlegen), erwartet);
    t.oeffnen().expect("world opens for its own account");
}

#[test]
fn a_folder_where_a_file_belongs_is_refused() {
    let t = geschlossen();
    let datei = t.welt().join("welt.json");
    let roh = fs::read(&datei).expect("file");
    fs::remove_file(&datei).expect("file is removed");
    fs::create_dir(&datei).expect("folder in its place");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Art);
    fs::remove_dir(&datei).expect("folder is removed");
    fs::write(&datei, roh).expect("file is back");
    modus(&t, "welt.json", 0o600);
    t.oeffnen().expect("world opens again");
}

#[test]
fn broken_json_and_unknown_fields_are_refused() {
    let t = geschlossen();
    let datei = t.welt().join("tickets/t1.json");
    let gut = fs::read(&datei).expect("file");
    // fs::write keeps the mode of an existing file.
    fs::write(&datei, b"{kaputt").expect("broken file");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Kaputt);
    let mut wert: serde_json::Value = serde_json::from_slice(&gut).expect("JSON");
    wert["fremd"] = serde_json::Value::from(1);
    fs::write(&datei, serde_json::to_vec(&wert).expect("bytes")).expect("file with an extra field");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Kaputt);
    let mut wert: serde_json::Value = serde_json::from_slice(&gut).expect("JSON");
    wert["kennung"] = serde_json::Value::from("t2");
    fs::write(&datei, serde_json::to_vec(&wert).expect("bytes")).expect("file of another ticket");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Kaputt);
    fs::write(&datei, &gut).expect("file is back");
    t.oeffnen().expect("world opens again");
    // A broken history line.
    let verlauf = t.welt().join("verlauf.jsonl");
    let mut roh = fs::read(&verlauf).expect("history");
    let gut_verlauf = roh.clone();
    roh.extend_from_slice(b"kein json\n");
    fs::write(&verlauf, &roh).expect("history with a broken line");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Kaputt);
    fs::write(&verlauf, &gut_verlauf).expect("history is back");
    // A stranger in the store folder.
    fs::write(t.welt().join("fremd.txt"), b"x").expect("stranger");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Kaputt);
}

#[test]
fn content_that_differs_from_the_history_is_refused() {
    let t = geschlossen();
    let datei = t.welt().join("tickets/t1.json");
    let gut = fs::read(&datei).expect("file");
    // A valid ticket with another title and an old stamp: not written by the history.
    let mut wert: serde_json::Value = serde_json::from_slice(&gut).expect("JSON");
    wert["titel"] = serde_json::Value::from("Anders");
    fs::write(&datei, serde_json::to_vec(&wert).expect("bytes")).expect("changed file");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Abweichung);
    // A stamp two lines ahead is no interrupted action.
    let mut wert: serde_json::Value = serde_json::from_slice(&gut).expect("JSON");
    let stand = wert["stand"].as_u64().expect("stamp");
    wert["stand"] = serde_json::Value::from(stand + 1000);
    fs::write(&datei, serde_json::to_vec(&wert).expect("bytes")).expect("stamp ahead");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Abweichung);
    // A missing file the history names.
    fs::remove_file(&datei).expect("file is removed");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Abweichung);
    fs::write(&datei, &gut).expect("file is back");
    modus(&t, "tickets/t1.json", 0o600);
    t.oeffnen().expect("world opens again");
}

#[test]
fn a_history_line_the_core_refuses_is_refused() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    tun(&mut d, &mensch(), neu("t1", &["haupt"], &[]));
    drop(d);
    let verlauf = t.welt().join("verlauf.jsonl");
    let mut roh = fs::read(&verlauf).expect("history");
    // The same creation again: the core refuses it with kennung_belegt.
    let zeilen: Vec<&[u8]> = roh
        .split(|b| *b == b'\n')
        .filter(|z| !z.is_empty())
        .collect();
    let mut zweite: serde_json::Value = serde_json::from_slice(zeilen[1]).expect("JSON");
    zweite["nummer"] = serde_json::Value::from(3);
    let mut neue = serde_json::to_vec(&zweite).expect("bytes");
    neue.push(b'\n');
    roh.extend_from_slice(&neue);
    fs::write(&verlauf, &roh).expect("history with a repeated line");
    assert_eq!(ablage_code(t.oeffnen()), AblageCode::Abweichung);
}
