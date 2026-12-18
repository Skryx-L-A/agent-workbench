//! The root of the service and the levels down to the store folder (contract 6.4): unsafe parents, a store folder
//! outside the root, a link on every level, a named pipe in place of a file or a folder. Every refusal has its
//! counter test: the same layout with safe modes opens.

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::{MENSCH, Testordner, ablage_code, ohne_kind, reiche_welt};
use crate::datei::{Angabe, Art, ablage_regel, eltern_regel};
use crate::{AblageCode, Weltdienst};

fn modus(pfad: &Path, m: u32) {
    fs::set_permissions(pfad, Permissions::from_mode(m)).expect("mode is set");
}

fn ordner(pfad: &Path) -> PathBuf {
    fs::create_dir(pfad).expect("folder is created");
    modus(pfad, 0o700);
    pfad.to_owned()
}

fn anlegen(t: &Testordner, wurzel: &Path, welt: &Path) -> Result<Weltdienst, crate::Fehler> {
    Weltdienst::anlegen(wurzel, welt, t.eigner(), "w1", "Testwelt", MENSCH, "haupt")
}

fn oeffnen(t: &Testordner, wurzel: &Path, welt: &Path) -> Result<Weltdienst, crate::Fehler> {
    ohne_kind(|| Weltdienst::oeffnen(wurzel, welt, t.eigner()))
}

/// A closed world with a few tickets in `wurzel/zwischen/welt`; gives the folder `zwischen` and the store folder.
fn tief(t: &Testordner, wurzel: &Path) -> (PathBuf, PathBuf) {
    let zwischen = ordner(&wurzel.join("zwischen"));
    let welt = zwischen.join("welt");
    let mut d = anlegen(t, wurzel, &welt).expect("world is created");
    reiche_welt(&mut d);
    drop(d);
    (zwischen, welt)
}

#[test]
fn a_parent_writable_for_group_or_others_is_refused() {
    let t = Testordner::neu();
    let wurzel = t.pfad().to_owned();
    let (zwischen, welt) = tief(&t, &wurzel);
    for stufe in [&zwischen, &wurzel] {
        for falsch in [0o720, 0o702, 0o770, 0o777, 0o1777] {
            modus(stufe, falsch);
            assert_eq!(
                ablage_code(oeffnen(&t, &wurzel, &welt)),
                AblageCode::Eltern,
                "mode {falsch:o} of {}",
                stufe.display()
            );
            let zweite = zwischen.join("zweite");
            assert_eq!(
                ablage_code(anlegen(&t, &wurzel, &zweite)),
                AblageCode::Eltern,
                "creation below mode {falsch:o} of {}",
                stufe.display()
            );
            modus(stufe, 0o700);
            assert!(!zweite.exists(), "a refused creation writes nothing");
        }
        // Counter test: the same layout with 0700, and with 0755 (readable, not writable for others), opens.
        oeffnen(&t, &wurzel, &welt).expect("world opens below 0700");
        modus(stufe, 0o755);
        oeffnen(&t, &wurzel, &welt).expect("world opens below 0755");
        modus(stufe, 0o700);
    }
}

#[test]
fn a_store_folder_outside_the_root_is_refused() {
    let t = Testordner::neu();
    let wurzel = ordner(&t.pfad().join("wurzel"));
    let draussen = t.pfad().join("draussen");
    assert_eq!(
        ablage_code(anlegen(&t, &wurzel, &draussen)),
        AblageCode::Ausserhalb
    );
    assert!(!draussen.exists(), "a refused creation writes nothing");
    let ueber = wurzel.join("..").join("draussen");
    assert_eq!(
        ablage_code(anlegen(&t, &wurzel, &ueber)),
        AblageCode::Ausserhalb
    );
    assert!(!draussen.exists(), "a refused creation writes nothing");
    assert_eq!(
        ablage_code(anlegen(&t, &wurzel, &wurzel)),
        AblageCode::Ausserhalb
    );
    assert_eq!(
        ablage_code(anlegen(&t, Path::new("wurzel"), Path::new("wurzel/welt"))),
        AblageCode::Ausserhalb
    );
    // A world that exists, opened with a root it is not below.
    let d = t.anlegen();
    drop(d);
    assert_eq!(
        ablage_code(oeffnen(&t, &wurzel, &t.welt())),
        AblageCode::Ausserhalb
    );
    // Counter test: the same world with its root, and a world below the other root.
    t.oeffnen().expect("world opens below its root");
    let drinnen = wurzel.join("welt");
    drop(anlegen(&t, &wurzel, &drinnen).expect("world is created below the root"));
    oeffnen(&t, &wurzel, &drinnen).expect("world opens below the root");
}

#[test]
fn a_link_on_every_level_is_refused() {
    let t = Testordner::neu();
    let echt = ordner(&t.pfad().join("echt"));
    let (zwischen, welt) = tief(&t, &echt);
    // The root itself as a link.
    let verweis = t.pfad().join("verweis");
    symlink(&echt, &verweis).expect("link");
    let ueber_verweis = verweis.join("zwischen").join("welt");
    assert_eq!(
        ablage_code(oeffnen(&t, &verweis, &ueber_verweis)),
        AblageCode::Verknuepfung,
        "root"
    );
    oeffnen(&t, &echt, &welt).expect("world opens below the real root");
    // Every folder and file below: moved out of the store and replaced by a link to the moved original.
    for (i, stufe) in [
        zwischen.clone(),
        welt.clone(),
        welt.join("tickets"),
        welt.join("tickets").join("t1.json"),
        welt.join("welt.json"),
        welt.join("verlauf.jsonl"),
    ]
    .into_iter()
    .enumerate()
    {
        let original = t.pfad().join(format!("original-{i}"));
        fs::rename(&stufe, &original).expect("level is moved");
        symlink(&original, &stufe).expect("link");
        assert_eq!(
            ablage_code(oeffnen(&t, &echt, &welt)),
            AblageCode::Verknuepfung,
            "link at {}",
            stufe.display()
        );
        fs::remove_file(&stufe).expect("link is removed");
        fs::rename(&original, &stufe).expect("level is back");
        oeffnen(&t, &echt, &welt).unwrap_or_else(|f| {
            panic!(
                "world opens again after the link at {}: {f}",
                stufe.display()
            )
        });
    }
}

/// `oeffnen` in a thread of its own; the test fails if it takes longer than ten seconds (a blocked open).
fn oeffnen_mit_frist(t: &Testordner) -> AblageCode {
    let (wurzel, welt, eigner) = (t.pfad().to_owned(), t.welt(), t.eigner());
    let (senden, empfangen) = mpsc::channel();
    thread::spawn(move || {
        let code = ablage_code(Weltdienst::oeffnen(&wurzel, &welt, eigner));
        let _ = senden.send(code);
    });
    empfangen
        .recv_timeout(Duration::from_secs(10))
        .expect("opening ends within ten seconds with an error of the store")
}

fn fifo(pfad: &Path) {
    let status = ohne_kind(|| {
        Command::new("mkfifo")
            .arg("-m")
            .arg("600")
            .arg(pfad)
            .status()
    })
    .expect("mkfifo runs");
    assert!(status.success(), "mkfifo {}", pfad.display());
}

#[test]
fn a_named_pipe_is_refused_and_does_not_block() {
    let t = Testordner::neu();
    let mut d = t.anlegen();
    reiche_welt(&mut d);
    drop(d);
    for rel in ["welt.json", "tickets/t1.json", "verlauf.jsonl"] {
        let pfad = t.welt().join(rel);
        let gut = fs::read(&pfad).expect("file");
        fs::remove_file(&pfad).expect("file is removed");
        fifo(&pfad);
        assert_eq!(oeffnen_mit_frist(&t), AblageCode::Art, "pipe at {rel}");
        fs::remove_file(&pfad).expect("pipe is removed");
        fs::write(&pfad, &gut).expect("file is back");
        modus(&pfad, 0o600);
        t.oeffnen()
            .unwrap_or_else(|f| panic!("world opens again after the pipe at {rel}: {f}"));
    }
    // A pipe in place of a subfolder.
    let tickets = t.welt().join("tickets");
    let weg = t.pfad().join("tickets-weg");
    fs::rename(&tickets, &weg).expect("folder is moved");
    fifo(&tickets);
    assert_eq!(oeffnen_mit_frist(&t), AblageCode::Art, "pipe at tickets");
    fs::remove_file(&tickets).expect("pipe is removed");
    fs::rename(&weg, &tickets).expect("folder is back");
    t.oeffnen().expect("world opens again");
}

fn code(ergebnis: crate::fehler::Ausgang<()>) -> AblageCode {
    ergebnis.expect_err("the rule refuses").code
}

#[test]
fn the_rules_decide_by_owner_and_mode() {
    let ich = 501;
    let fremd = 502;
    let a = |art, uid, modus| Angabe { art, uid, modus };
    // Parents: root or the service account, not writable for group or others.
    for gut in [
        a(Art::Ordner, 0, 0o755),
        a(Art::Ordner, 0, 0o700),
        a(Art::Ordner, ich, 0o700),
        a(Art::Ordner, ich, 0o755),
        a(Art::Ordner, ich, 0o711),
    ] {
        eltern_regel(&gut, ich, "Stufe").unwrap_or_else(|f| panic!("{gut:?}: {f}"));
    }
    for falsch in [
        a(Art::Ordner, fremd, 0o700),
        a(Art::Ordner, fremd, 0o755),
        a(Art::Ordner, ich, 0o720),
        a(Art::Ordner, ich, 0o702),
        a(Art::Ordner, 0, 0o775),
        a(Art::Ordner, 0, 0o1777),
    ] {
        assert_eq!(
            code(eltern_regel(&falsch, ich, "Stufe")),
            AblageCode::Eltern,
            "{falsch:?}"
        );
    }
    assert_eq!(
        code(eltern_regel(&a(Art::Datei, ich, 0o700), ich, "Stufe")),
        AblageCode::Art
    );
    // The store: the service account alone, exactly 0700 and 0600, the right kind.
    ablage_regel(&a(Art::Ordner, ich, 0o700), Art::Ordner, ich, ".").expect("store folder");
    ablage_regel(&a(Art::Datei, ich, 0o600), Art::Datei, ich, "welt.json").expect("file");
    for (falsch, art, erwartet) in [
        (a(Art::Ordner, 0, 0o700), Art::Ordner, AblageCode::Eigner),
        (
            a(Art::Ordner, fremd, 0o700),
            Art::Ordner,
            AblageCode::Eigner,
        ),
        (a(Art::Datei, fremd, 0o600), Art::Datei, AblageCode::Eigner),
        (a(Art::Ordner, ich, 0o755), Art::Ordner, AblageCode::Modus),
        (a(Art::Ordner, ich, 0o1700), Art::Ordner, AblageCode::Modus),
        (a(Art::Datei, ich, 0o640), Art::Datei, AblageCode::Modus),
        (a(Art::Datei, ich, 0o4600), Art::Datei, AblageCode::Modus),
        (a(Art::Datei, ich, 0o700), Art::Ordner, AblageCode::Art),
        (a(Art::Andere, ich, 0o600), Art::Datei, AblageCode::Art),
    ] {
        assert_eq!(
            code(ablage_regel(&falsch, art, ich, "x")),
            erwartet,
            "{falsch:?} as {art:?}"
        );
    }
}
