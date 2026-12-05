//! Parts of the start under Linux that run without the seams of the test build: the remedy of `halter.ablage_rechte`
//! (`start::ablage_abhilfe`) and the check of the folder of the chain (`start::kette_pruefen`), called directly with folders of
//! the test. The tests of the program with its seams stand in `start.rs`.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use halter::code::Startfehler;
use halter::start::{self, Orte};

static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
/// The primary group of the person in the file of the accounts of a set-up: never the group of a folder of the test.
const HAUPTGRUPPE: u32 = 3_999_999_998;

fn uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// A new folder of its own below the target folder of the tests, mode 0700.
fn ordner() -> PathBuf {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let p = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("hs-ohne-naht-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&p)
        .expect("folder");
    p
}

fn modus(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).expect("mode");
}

/// The home of a person with the four levels above `geheim` in the mode `m`, and the places of the start that name its
/// accounts: the primary group of the person is [`HAUPTGRUPPE`], so no folder of the test belongs to the private group.
fn aufbau(m: u32) -> (PathBuf, Orte) {
    let wurzel = ordner();
    let heim = wurzel.join("heim");
    std::fs::create_dir(&heim).expect("home");
    modus(&heim, 0o700);
    let mut p = heim.clone();
    for e in &halter::ablage::EBENEN[..4] {
        p = p.join(e);
        std::fs::create_dir(&p).expect("level");
        modus(&p, m);
    }
    std::fs::write(
        wurzel.join("passwd"),
        format!(
            "root:x:0:0:root:/root:/bin/sh\nperson:x:{}:{HAUPTGRUPPE}::{}:/bin/sh\n",
            uid(),
            heim.display()
        ),
    )
    .expect("passwd");
    std::fs::write(wurzel.join("group"), "root:x:0:\n").expect("group");
    std::fs::write(
        wurzel.join("nsswitch.conf"),
        "passwd: files systemd\ngroup: files systemd\n",
    )
    .expect("nsswitch");
    let orte = Orte {
        konfig: wurzel.join("halter.json"),
        konfig_eigner: uid(),
        konfig_eltern: Vec::new(),
        passwd: wurzel.join("passwd"),
        gruppen: wurzel.join("group"),
        nsswitch: wurzel.join("nsswitch.conf"),
        laufzeit: None,
    };
    (heim, orte)
}

/// The remedy names the levels that a group that is not the private group may write, in the order of the levels, each as its
/// path, after `chmod g-w`; with no such level, or without the file of the accounts, there is none.
#[test]
fn abhilfe_nennt_die_gruppenschreibbaren_ebenen() {
    let (heim, orte) = aufbau(0o775);
    let h = heim.display();
    assert_eq!(
        start::ablage_abhilfe(&orte, uid()),
        Some(format!(
            "chmod g-w {h}/.local {h}/.local/state {h}/.local/state/agent-workbench {h}/.local/state/agent-workbench/halter"
        ))
    );
    let (_, orte) = aufbau(0o700);
    assert_eq!(
        start::ablage_abhilfe(&orte, uid()),
        None,
        "no level writable for a group"
    );
    let (_, mut orte) = aufbau(0o775);
    orte.passwd = orte.passwd.with_file_name("fehlt");
    assert_eq!(
        start::ablage_abhilfe(&orte, uid()),
        None,
        "no file of the accounts"
    );
}

/// The folder of the chain below `halter`: made at 0700, with `files` made inside it before the check (name and mode).
fn kette_mit(dateien: &[(&str, u32)]) -> PathBuf {
    let halter = ordner();
    let kette = halter.join("protokoll");
    std::fs::create_dir(&kette).expect("chain folder");
    modus(&kette, 0o700);
    for (name, m) in dateien {
        let p = kette.join(name);
        std::fs::write(&p, b"{}\n").expect("file");
        modus(&p, *m);
    }
    halter
}

/// Only the files `halter*.jsonl` of the folder are looked at: each must be an ordinary file of the own uid, writable for it. A
/// file of another name or of another ending is left alone, whatever its mode.
#[test]
fn kette_prueft_genau_die_dateien_halter_jsonl() {
    let ok = kette_mit(&[
        ("halter-2026-12.jsonl", 0o600),
        ("halter.anker.jsonl", 0o600),
    ]);
    assert_eq!(start::kette_pruefen(&ok, uid()), Ok(ok.join("protokoll")));
    // other names and endings are not looked at: an unwritable file does not end the start
    let fremd = kette_mit(&[
        ("halter-2026-12.jsonl", 0o600),
        ("fremd.jsonl", 0o400),
        ("halter.txt", 0o400),
        ("notiz", 0o400),
    ]);
    assert_eq!(
        start::kette_pruefen(&fremd, uid()),
        Ok(fremd.join("protokoll"))
    );
    // a file of the chain that is not writable ends the start
    for name in ["halter-2026-12.jsonl", "halter.anker.jsonl", "halter.jsonl"] {
        let h = kette_mit(&[("halter-2026-11.jsonl", 0o600), (name, 0o400)]);
        assert_eq!(
            start::kette_pruefen(&h, uid()),
            Err(Startfehler::KetteRechte),
            "{name}"
        );
    }
    // a link with the name of a file of the chain is no ordinary file
    let h = kette_mit(&[("halter-2026-12.jsonl", 0o600)]);
    std::os::unix::fs::symlink(
        h.join("protokoll/halter-2026-12.jsonl"),
        h.join("protokoll/halter-verweis.jsonl"),
    )
    .expect("link");
    assert_eq!(
        start::kette_pruefen(&h, uid()),
        Err(Startfehler::KetteRechte)
    );
}
