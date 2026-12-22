//! The collectors against a made-up file tree and a stand-in for the programs they start. No real machine state is read.
#![cfg(unix)] // the collection and the program read a Unix machine (see `src/main.rs`)

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use formate::kette::sha256_hex;
use werkbank_pruefen::bewerte::{STELLE_LINUX, bewerte, kuerzen};
use werkbank_pruefen::lage::{Abweichung, Lage};
use werkbank_pruefen::manifest::{PFLICHT, PROFIL_A, PROFIL_B, STARTER};
use werkbank_pruefen::sammeln::{
    Ausgabe, Echt, Kennwerte, PROGRAMME, STDERR_GRENZE, STDOUT_GRENZE, System, Umgebung,
    anhang_trifft, aufruf_kennung, aufrufer, dienst_aus, halter_kette_aus, neustart_aus,
    nutzer_gut, reale_uid, rollengruppe_zustand, rollenprogramm_zustand, wert,
};

/// The answer of `systemctl show` for a running unit without a main process (no judgment on a restart) and with an id of its run.
const ZEIGEN_AKTIV: &str = "LoadState=loaded\nActiveState=active\nMainPID=0\nExecMainStartTimestamp=\nInvocationID=0123456789abcdef0123456789abcdef\n";

/// One answer: the program, a part of its command line, and what it returns (`None` = did not run).
type Antwort = (&'static str, &'static str, Option<(i32, String)>);

/// Answers the programs the collectors start; remembers each call.
struct Attrappe {
    antworten: Vec<Antwort>,
    aufrufe: RefCell<Vec<String>>,
}

impl System for Attrappe {
    fn befehl(&self, programm: &str, args: &[&str], _frist: Duration) -> Option<Ausgabe> {
        let zeile = format!("{programm} {}", args.join(" "));
        self.aufrufe.borrow_mut().push(zeile.clone());
        self.antworten
            .iter()
            .find(|(p, teil, _)| *p == programm && zeile.contains(teil))
            .and_then(|(_, _, a)| a.clone())
            .map(|(rc, stdout)| Ausgabe {
                rc: Some(rc),
                // A failing stand-in answers on standard error, as the real programs do.
                stderr: if rc == 0 {
                    String::new()
                } else {
                    stdout.clone()
                },
                stdout,
                stdout_gekuerzt: false,
                stderr_gekuerzt: false,
            })
    }

    /// A file of root with setgid cannot be made by a test: an answer `("kennwerte", <end of the path>, Some((0, "<uid>
    /// <gid> <octal mode> datei|anders")))` stands in for the look at that path; any other path is looked at for real.
    fn kennwerte(&self, pfad: &Path) -> std::io::Result<Option<Kennwerte>> {
        let text = pfad.to_string_lossy();
        let Some((_, _, antwort)) = self
            .antworten
            .iter()
            .find(|(p, teil, _)| *p == "kennwerte" && text.ends_with(teil))
        else {
            return Echt.kennwerte(pfad);
        };
        let Some((_, w)) = antwort else {
            return Err(std::io::Error::other("look failed"));
        };
        let f: Vec<&str> = w.split(' ').collect();
        Ok(Some(Kennwerte {
            uid: f[0].parse().expect("uid"),
            gid: f[1].parse().expect("gid"),
            modus: u32::from_str_radix(f[2], 8).expect("mode"),
            datei: f[3] == "datei",
        }))
    }
}

fn eigener_ordner(name: &str) -> PathBuf {
    let o = std::env::temp_dir().join(format!("wb-pruefen-sammeln-{}-{name}", std::process::id()));
    fs::remove_dir_all(&o).ok();
    fs::create_dir_all(&o).expect("folder");
    o
}

fn schreiben(wurzel: &Path, rel: &str, inhalt: &[u8], modus: u32) {
    let p = wurzel.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("folders");
    fs::write(&p, inhalt).expect("write");
    fs::set_permissions(&p, fs::Permissions::from_mode(modus)).expect("mode");
}

fn eigene_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    // The owner of a file made now, not of the temp folder (on a machine with a shared tmpfs that is root).
    let datei = std::env::temp_dir().join(format!(
        "wb-pruefen-uid-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&datei, b"x").expect("probe file");
    let uid = fs::metadata(&datei).expect("probe").uid();
    fs::remove_file(&datei).ok();
    uid
}

/// A manifest for the made-up tree: the required files and the profile of form A, each with size and hash.
fn baum(wurzel: &Path, version: &str, testbau: bool) {
    let mut dateien = Vec::new();
    let mut liste: Vec<(String, &str)> =
        PFLICHT.iter().map(|(p, a)| ((*p).to_owned(), *a)).collect();
    liste.push((PROFIL_A.to_owned(), "daten"));
    liste.push((STARTER.to_owned(), "programm"));
    for (pfad, art) in &liste {
        let inhalt = format!("inhalt von {pfad}").into_bytes();
        schreiben(wurzel, pfad, &inhalt, 0o644);
        dateien.push(format!(
            r#"{{"pfad":"{pfad}","groesse":{},"sha256":"{}","art":"{art}"}}"#,
            inhalt.len(),
            sha256_hex(&inhalt)
        ));
    }
    let text = format!(
        r#"{{"fassung":1,"paket":"werkbank","version":"{version}","plattform":"ubuntu-26.04-x64","bau":"{}","merkmale":[],"dateien":[{}],"bibliotheken":3}}"#,
        if testbau { "test" } else { "auslieferung" },
        dateien.join(",")
    );
    schreiben(
        wurzel,
        "usr/share/werkbank/manifest.json",
        text.as_bytes(),
        0o644,
    );
    // the role group of the bridge (addendum "Rolle aus der Gruppe"): no member, no password
    schreiben(
        wurzel,
        "etc/group",
        b"root:x:0:\nanna:x:1000:\nwb-bruecke:x:991:\n",
        0o644,
    );
    if !wurzel.join("etc/passwd").exists() {
        schreiben(
            wurzel,
            "etc/passwd",
            b"root:x:0:0:root:/root:/bin/bash\n",
            0o644,
        );
    }
}

/// The look at the role program as the package leaves it: root, the group `wb-bruecke` (991), 2755.
fn rollenprogramm_gut() -> Antwort {
    (
        "kennwerte",
        "usr/lib/werkbank/werkbank-modellweg",
        Some((0, "0 991 2755 datei".to_owned())),
    )
}

fn nutzerdaten(wurzel: &Path, uid_modus_ok: bool) {
    let o = wurzel.join("var/lib/werkbank/anna");
    fs::create_dir_all(o.join("vorfuehr-vault")).expect("folders");
    let modus = if uid_modus_ok { 0o700 } else { 0o755 };
    fs::set_permissions(&o, fs::Permissions::from_mode(modus)).expect("mode");
    fs::set_permissions(o.join("vorfuehr-vault"), fs::Permissions::from_mode(0o700)).expect("mode");
    schreiben(
        wurzel,
        "var/lib/werkbank/anna/einstellungen.json",
        br#"{"fassung":1}"#,
        0o600,
    );
    schreiben(
        wurzel,
        "var/lib/werkbank/anna/modellweg.schluessel",
        b"x",
        0o600,
    );
    // The store of the holder below the home from `passwd` (addendum holder), every level 0700.
    schreiben(
        wurzel,
        "etc/passwd",
        b"root:x:0:0:root:/root:/bin/bash\nanna:x:1000:1000:Anna:/srv/beispiel/anna:/bin/bash\n",
        0o644,
    );
    let mut ebene = wurzel.join("srv/beispiel/anna");
    fs::create_dir_all(&ebene).expect("home");
    for name in [".local", "state", "agent-workbench", "halter", "geheim"] {
        ebene.push(name);
        fs::create_dir_all(&ebene).expect("level");
        fs::set_permissions(&ebene, fs::Permissions::from_mode(0o700)).expect("mode");
    }
    schreiben(wurzel, ANMELDUNG, b"abc123-Zeichen\n", 0o600);
}

/// The sign-in file in the store of the holder of the made-up tree.
const ANMELDUNG: &str =
    "srv/beispiel/anna/.local/state/agent-workbench/halter/geheim/anmeldung.copilot";
/// The levels of the store, from `.local` to `geheim`.
const EBENEN: [&str; 5] = [
    "srv/beispiel/anna/.local",
    "srv/beispiel/anna/.local/state",
    "srv/beispiel/anna/.local/state/agent-workbench",
    "srv/beispiel/anna/.local/state/agent-workbench/halter",
    "srv/beispiel/anna/.local/state/agent-workbench/halter/geheim",
];

fn attrappe_ok(uid: u32) -> Attrappe {
    let u: &'static str = Box::leak(format!("{uid}\n").into_boxed_str());
    Attrappe {
        antworten: vec![
            ("id", "-u", Some((0, u.to_owned()))),
            ("id", "-g", Some((0, "1000\n".to_owned()))),
            ("dpkg-query", "werkbank", Some((0, "1.2.3".to_owned()))),
            ("systemctl", ".service", Some((0, ZEIGEN_AKTIV.to_owned()))),
            ("setpriv", "bwrap", Some((0, String::new()))),
            ("journalctl", "wb-halter", Some((0, String::new()))),
            rollenprogramm_gut(),
        ],
        aufrufe: RefCell::new(Vec::new()),
    }
}

fn lage_mit(wurzel: &Path, system: &Attrappe, nutzer: Option<&str>) -> Lage {
    Umgebung {
        wurzel: wurzel.to_path_buf(),
        nutzer: nutzer.map(str::to_owned),
        root: true,
        system,
    }
    .lage()
}

#[test]
fn ein_gesunder_baum_ist_gruen() {
    let w = eigener_ordner("gruen");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let sys = attrappe_ok(eigene_uid());
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(lage.nutzerordner, "ok");
    assert_eq!(lage.schluessel, "ok");
    assert_eq!(lage.vault, "ok");
    assert_eq!(lage.einstellungen.zustand, "ok");
    assert_eq!(lage.paketstand.manifest, "ok");
    assert!(!lage.paketstand.testbau && !lage.paketstand.version_abweichend);
    assert!(
        lage.paketstand.dateien.is_empty(),
        "{:?}",
        lage.paketstand.dateien
    );
    assert!(lage.dienste.iter().all(|(_, z)| z == "ok"));
    // No lock file in the made-up tree: the lock is off, the probe `true` runs through the stand-in and passes.
    assert_eq!(lage.apparmor, "ok");
    let r = bewerte(&lage);
    assert_eq!(
        (r.rc, r.zeilen),
        (0, vec!["pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()])
    );
    fs::remove_dir_all(&w).ok();
}

/// A healthy tree for the person `anna`; with `zweites_konto` a second human account `bert` is in `etc/passwd` (two accounts).
fn baum_der_person(name: &str, zweites_konto: bool) -> PathBuf {
    let w = eigener_ordner(name);
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    if zweites_konto {
        schreiben(
            &w,
            "etc/passwd",
            concat!(
                "root:x:0:0:root:/root:/bin/bash\n",
                "anna:x:1000:1000:Anna:/srv/beispiel/anna:/bin/bash\n",
                "bert:x:1001:1001:Bert:/srv/beispiel/bert:/bin/bash\n",
            )
            .as_bytes(),
            0o644,
        );
    }
    w
}

/// The mark of the set-up of the person and the install configuration of the decision point, by the uid the stand-in answers.
fn marke(w: &Path, uid: u32) {
    schreiben(
        w,
        &format!("var/lib/werkbank/eingerichtet/{uid}"),
        b"anna",
        0o644,
    );
}

fn stellenkonfig(w: &Path, uid: u32, modus: u32) {
    schreiben(
        w,
        &format!("etc/werkbank/stelle/{uid}.json"),
        br#"{"fassung":1}"#,
        modus,
    );
}

/// A108 under Linux: the person is set up (mark there) but the install configuration of the decision point is missing, and the
/// machine has two accounts: no finding, exit 20, the last line names `sudo dpkg-reconfigure werkbank`.
#[test]
fn eingerichtet_ohne_stellenkonfiguration_und_zwei_konten_gibt_20_mit_dem_linux_satz() {
    let w = baum_der_person("stelle-fehlt", true);
    let uid = eigene_uid();
    marke(&w, uid);
    let sys = attrappe_ok(uid);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(lage.konten, 2);
    assert!(lage.stelle_fehlt);
    let r = bewerte(&lage);
    assert_eq!(r.rc, 20);
    assert_eq!(r.zeilen, vec![STELLE_LINUX.to_owned()]);
    assert_eq!(
        STELLE_LINUX,
        "pruef.stelle_einrichten: Installation fertig, Stelle einrichten. Befehl: sudo dpkg-reconfigure werkbank"
    );
    assert!(!STELLE_LINUX.contains("wb stelle einrichten"));
    fs::remove_dir_all(&w).ok();
}

/// With the install configuration the decision point is there. Only the existence is asked: a file without any right
/// (never read) counts as there, and a folder of that name does not.
#[test]
fn mit_stellenkonfiguration_fehlt_die_stelle_nicht_und_der_inhalt_wird_nie_gelesen() {
    let w = baum_der_person("stelle-da", true);
    let uid = eigene_uid();
    marke(&w, uid);
    stellenkonfig(&w, uid, 0o000);
    let sys = attrappe_ok(uid);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(!lage.stelle_fehlt);
    let r = bewerte(&lage);
    assert_eq!(
        (r.rc, r.zeilen),
        (0, vec!["pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()])
    );
    fs::remove_file(w.join(format!("etc/werkbank/stelle/{uid}.json"))).expect("remove");
    fs::create_dir_all(w.join(format!("etc/werkbank/stelle/{uid}.json"))).expect("folder");
    assert!(
        lage_mit(&w, &sys, Some("anna")).stelle_fehlt,
        "a folder is no file"
    );
    fs::remove_dir_all(&w).ok();
}

/// Without the mark the person is not set up: the decision point is not missing, and the folder of the user says what is wrong.
#[test]
fn ohne_marke_fehlt_die_stelle_nicht_und_eine_nicht_eingerichtete_person_ist_ein_befund() {
    let w = baum_der_person("stelle-ohne-marke", true);
    let uid = eigene_uid();
    let sys = attrappe_ok(uid);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(!lage.stelle_fehlt, "no mark, no configuration");
    // A mark of another uid does not count.
    marke(&w, uid + 1);
    assert!(!lage_mit(&w, &sys, Some("anna")).stelle_fehlt);
    // Without a user the state cannot be told: the mark of this uid is there, but no uid is known.
    marke(&w, uid);
    assert!(!lage_mit(&w, &sys, None).stelle_fehlt);
    // A person who is not set up (no mark, no user folder): finding `pruef.nutzerordner_fehlt`, exit 1, no line of the decision point.
    fs::remove_dir_all(w.join("var/lib/werkbank/anna")).expect("remove");
    fs::remove_file(w.join(format!("var/lib/werkbank/eingerichtet/{uid}"))).expect("remove");
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(!lage.stelle_fehlt);
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.nutzerordner_fehlt:")),
        "{:?}",
        r.zeilen
    );
    assert!(
        !r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.stelle_einrichten"))
    );
    // No user at all: every check of the user is `nicht_pruefbar`, a finding, never exit 20.
    let r = bewerte(&lage_mit(&w, &sys, None));
    assert_eq!(r.rc, 1);
    assert!(
        !r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.stelle_einrichten"))
    );
    fs::remove_dir_all(&w).ok();
}

/// Counter-sample 1: the decision point is missing, the machine has one account: exit 0.
#[test]
fn fehlende_stelle_bei_einem_konto_gibt_0() {
    let w = baum_der_person("stelle-ein-konto", false);
    let uid = eigene_uid();
    marke(&w, uid);
    let sys = attrappe_ok(uid);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(lage.stelle_fehlt);
    assert_eq!(lage.konten, 1);
    let r = bewerte(&lage);
    assert_eq!(
        (r.rc, r.zeilen),
        (0, vec!["pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()])
    );
    fs::remove_dir_all(&w).ok();
}

/// Counter-sample 2: any finding gives exit 1 and no line of the decision point.
#[test]
fn fehlende_stelle_mit_einem_befund_gibt_1_ohne_die_stellenzeile() {
    let w = baum_der_person("stelle-befund", true);
    let uid = eigene_uid();
    marke(&w, uid);
    fs::set_permissions(
        w.join("var/lib/werkbank/anna"),
        fs::Permissions::from_mode(0o755),
    )
    .expect("mode");
    let sys = attrappe_ok(uid);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(lage.stelle_fehlt);
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert!(
        !r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.stelle_einrichten")),
        "{:?}",
        r.zeilen
    );
    assert_eq!(
        r.zeilen.last().map(String::as_str),
        Some("pruef.rot: 1 Befunde.")
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ohne_nutzer_sind_dienste_ordner_und_schluessel_nicht_pruefbar() {
    let w = eigener_ordner("ohne-nutzer");
    baum(&w, "1.2.3", false);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let lage = lage_mit(&w, &attrappe_ok(0), None);
    assert!(lage.dienste.iter().all(|(_, z)| z == "nicht_pruefbar"));
    for z in [&lage.nutzerordner, &lage.schluessel, &lage.vault] {
        assert_eq!(z, "nicht_pruefbar");
    }
    assert_eq!(lage.einstellungen.zustand, "nicht_pruefbar");
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    fs::remove_dir_all(&w).ok();
}

#[test]
fn der_schluessel_wird_nach_art_eigentuemer_modus_und_leere_beurteilt_nie_nach_inhalt() {
    let w = eigener_ordner("schluessel");
    nutzerdaten(&w, true);
    let pfad = w.join("var/lib/werkbank/anna/modellweg.schluessel");
    let uid = eigene_uid();
    let sys = attrappe_ok(uid);
    let z = |w: &Path| lage_mit(w, &sys, Some("anna")).schluessel;
    assert_eq!(z(&w), "ok");
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o644)).expect("mode");
    assert_eq!(z(&w), "modus");
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("mode");
    fs::write(&pfad, b"").expect("empty");
    assert_eq!(z(&w), "leer");
    fs::remove_file(&pfad).expect("remove");
    assert_eq!(z(&w), "fehlt");
    fs::create_dir(&pfad).expect("dir");
    assert_eq!(z(&w), "art");
    fs::remove_dir(&pfad).expect("dir");
    symlink("/etc/hostname", &pfad).expect("link");
    assert_eq!(z(&w), "art", "a link is not an ordinary file");
    let andere = attrappe_ok(uid + 1);
    fs::remove_file(&pfad).expect("remove");
    schreiben(
        &w,
        "var/lib/werkbank/anna/modellweg.schluessel",
        b"x",
        0o600,
    );
    assert_eq!(
        lage_mit(&w, &andere, Some("anna")).schluessel,
        "eigentuemer"
    );
    for a in sys.aufrufe.borrow().iter() {
        assert!(
            !a.contains("schluessel"),
            "the key file never appears in a command: {a}"
        );
    }
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_ebenen_der_ablage_werden_ohne_verweis_vor_der_anmeldedatei_beurteilt() {
    let w = eigener_ordner("ablage");
    nutzerdaten(&w, true);
    let uid = eigene_uid();
    let sys = attrappe_ok(uid);
    let z = |w: &Path| lage_mit(w, &sys, Some("anna")).copilot;
    assert_eq!(z(&w), "ok");
    // A level writable by group or others, and `geheim` not exactly 0700.
    for ebene in EBENEN {
        for modus in [0o720, 0o702] {
            fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(z(&w), "ablage", "{ebene} {modus:o}");
        }
        fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(0o700)).expect("mode");
    }
    for modus in [0o750, 0o500, 0o1700] {
        fs::set_permissions(w.join(EBENEN[4]), fs::Permissions::from_mode(modus)).expect("mode");
        assert_eq!(z(&w), "ablage", "geheim {modus:o}");
    }
    fs::set_permissions(w.join(EBENEN[4]), fs::Permissions::from_mode(0o700)).expect("mode");
    fs::set_permissions(w.join(EBENEN[3]), fs::Permissions::from_mode(0o750)).expect("mode");
    assert_eq!(z(&w), "ok", "only geheim needs exactly 0700");
    fs::set_permissions(w.join(EBENEN[3]), fs::Permissions::from_mode(0o700)).expect("mode");
    // A level that is a link to a good store elsewhere is never followed; a level that is a file is no store.
    let state = w.join(EBENEN[1]);
    let anders = w.join("anderswo-state");
    fs::rename(&state, &anders).expect("move");
    symlink(&anders, &state).expect("link");
    assert_eq!(z(&w), "ablage", "a link level");
    fs::remove_file(&state).expect("link away");
    fs::write(&state, b"x").expect("file");
    assert_eq!(z(&w), "ablage", "a file level");
    fs::remove_file(&state).expect("file away");
    // A missing level is a missing sign-in, and nothing is made.
    assert_eq!(z(&w), "fehlt");
    assert!(!state.exists(), "the check makes no level");
    fs::rename(&anders, &state).expect("back");
    assert_eq!(z(&w), "ok");
    // The home comes from `passwd`: an entry without an absolute home or without the user is not checkable.
    schreiben(
        &w,
        "etc/passwd",
        b"anna:x:1000:1000::srv/beispiel/anna:/bin/sh\n",
        0o644,
    );
    assert_eq!(z(&w), "nicht_pruefbar");
    schreiben(
        &w,
        "etc/passwd",
        b"bert:x:1000:1000::/srv/beispiel/anna:/bin/sh\n",
        0o644,
    );
    assert_eq!(z(&w), "nicht_pruefbar");
    schreiben(
        &w,
        "etc/passwd",
        b"anna:x:1000:1000::/srv/beispiel/fehlt:/bin/sh\n",
        0o644,
    );
    assert_eq!(z(&w), "fehlt", "a home that is not there");
    fs::remove_dir_all(&w).ok();
}

/// Decision of the orchestrator, 28.11.2026 (rule of the holder, point "Private Gruppe"): a level above `geheim` may be
/// writable for its group when that group is the private group of the user after `etc/passwd` and `etc/group` below the
/// root; a second member, a second account with the group, o+w, `geheim` not 0700 and a group file that cannot be read
/// refuse as before (the test `die_private_gruppe_darf_die_ebenen_ueber_geheim_beschreiben`).
///
/// The made-up tree of the user with the private group: `etc/passwd`, `etc/group` and a good `etc/nsswitch.conf`
/// below the root, every level above `geheim` 0775. Gives the root, uid, gid, passwd and group.
fn privat_aufbau(name: &str) -> (PathBuf, u32, u32, String, String) {
    use std::os::unix::fs::MetadataExt;
    let w = eigener_ordner(name);
    nutzerdaten(&w, true);
    let uid = eigene_uid();
    let gid = fs::metadata(w.join(EBENEN[0])).expect("level").gid();
    let passwd = format!(
        "root:x:0:0:root:/root:/bin/bash\nanna:x:{uid}:{gid}:Anna:/srv/beispiel/anna:/bin/bash\n"
    );
    let group = format!("root:x:0:\nsudo:x:27:anna,bert\nanna:x:{gid}:\n");
    schreiben(&w, "etc/passwd", passwd.as_bytes(), 0o644);
    schreiben(
        &w,
        "etc/nsswitch.conf",
        b"passwd:         files systemd\ngroup:          files systemd\n",
        0o644,
    );
    schreiben(&w, "etc/group", group.as_bytes(), 0o644);
    for ebene in &EBENEN[..4] {
        fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(0o775)).expect("mode");
    }
    (w, uid, gid, passwd, group)
}

/// Addendum 1 (28.11.2026): the switch of the name services names another source, or cannot be read: refused, and
/// one note with the remedy for each of the four levels.
#[test]
fn ohne_pruefbare_namensdienste_gilt_keine_private_gruppe_und_die_abhilfe_nennt_die_pfade() {
    let (w, uid, _, _, _) = privat_aufbau("privat-nss");
    let sys = attrappe_ok(uid);
    let z = |w: &Path| lage_mit(w, &sys, Some("anna")).copilot;
    let ablage_zeile = |w: &Path| {
        bewerte(&lage_mit(w, &sys, Some("anna")))
            .zeilen
            .iter()
            .any(|z| z.starts_with("pruef.copilot_ablage: "))
    };
    assert_eq!(z(&w), "ok");
    let oben: Vec<String> = EBENEN[..4].iter().map(|e| format!("/{e}")).collect();
    let notes = |w: &Path| -> Vec<String> {
        bewerte(&lage_mit(w, &sys, Some("anna")))
            .zeilen
            .into_iter()
            .filter(|z| z.starts_with("pruef.hinweis_copilot_gruppe: "))
            .collect()
    };
    let erwartet: Vec<String> = oben
        .iter()
        .map(|p| format!("pruef.hinweis_copilot_gruppe: Die Gruppe ist nicht als private Gruppe pruefbar. Abhilfe: chmod g-w {p}"))
        .collect();
    let nss_gut = fs::read(w.join("etc/nsswitch.conf")).expect("nsswitch");
    for (grund, text) in [
        ("sss", Some(&b"passwd: files sss\ngroup: files sss\n"[..])),
        (
            "ldap",
            Some(&b"passwd: files ldap\ngroup: files ldap\n"[..]),
        ),
        ("missing", None),
    ] {
        let _ = fs::remove_file(w.join("etc/nsswitch.conf"));
        if let Some(t) = text {
            schreiben(&w, "etc/nsswitch.conf", t, 0o644);
        }
        let lage = lage_mit(&w, &sys, Some("anna"));
        assert_eq!(lage.copilot, "ablage", "{grund}");
        assert_eq!(lage.copilot_gruppe, oben, "{grund}");
        assert!(ablage_zeile(&w), "{grund}");
        assert_eq!(notes(&w), erwartet, "{grund}");
    }
    // with sss: a level without group write is not named, and the walk stops at a level that is no folder
    schreiben(
        &w,
        "etc/nsswitch.conf",
        b"passwd: files sss\ngroup: files sss\n",
        0o644,
    );
    fs::set_permissions(w.join(EBENEN[0]), fs::Permissions::from_mode(0o755)).expect("mode");
    assert_eq!(
        lage_mit(&w, &sys, Some("anna")).copilot_gruppe,
        oben[1..].to_vec(),
        ".local without group write"
    );
    fs::set_permissions(w.join(EBENEN[0]), fs::Permissions::from_mode(0o775)).expect("mode");
    let state = w.join(EBENEN[1]);
    let weg = w.join("state-weg");
    fs::rename(&state, &weg).expect("move");
    schreiben(&w, EBENEN[1], b"x", 0o664);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(lage.copilot, "ablage", "a file level");
    assert_eq!(
        lage.copilot_gruppe,
        oben[..1].to_vec(),
        "a file level stops the walk"
    );
    fs::remove_file(&state).expect("file away");
    fs::rename(&weg, &state).expect("back");
    schreiben(&w, "etc/nsswitch.conf", &nss_gut, 0o644);
    assert_eq!(z(&w), "ok", "the good switch again");
    assert!(notes(&w).is_empty(), "no note with the good switch");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_private_gruppe_darf_die_ebenen_ueber_geheim_beschreiben() {
    let (w, uid, gid, passwd, group) = privat_aufbau("privat");
    let sys = attrappe_ok(uid);
    let z = |w: &Path| lage_mit(w, &sys, Some("anna")).copilot;
    let ablage_zeile = |w: &Path| {
        bewerte(&lage_mit(w, &sys, Some("anna")))
            .zeilen
            .iter()
            .any(|z| z.starts_with("pruef.copilot_ablage: "))
    };
    for modus in [0o775, 0o770] {
        for ebene in &EBENEN[..4] {
            fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(modus)).expect("mode");
        }
        assert_eq!(z(&w), "ok", "every level above geheim {modus:o}");
        assert!(!ablage_zeile(&w), "no line pruef.copilot_ablage");
    }
    assert!(
        lage_mit(&w, &sys, Some("anna")).copilot_gruppe.is_empty(),
        "the private group needs no remedy"
    );
    let falsch: [(&str, String, String); 4] = [
        (
            "second member",
            passwd.clone(),
            group.replace(&format!("anna:x:{gid}:"), &format!("anna:x:{gid}:bert")),
        ),
        (
            "second account with the group",
            format!(
                "{passwd}bert:x:{}:{gid}::/srv/beispiel/bert:/bin/sh\n",
                uid + 1
            ),
            group.clone(),
        ),
        (
            "the private group is another one than that of the levels",
            passwd.replace(&format!(":{uid}:{gid}:"), &format!(":{uid}:{}:", gid + 1)),
            group.replace(&format!("anna:x:{gid}:"), &format!("anna:x:{}:", gid + 1)),
        ),
        (
            "a line in the form of NIS",
            passwd.clone(),
            format!("{group}+:::\n"),
        ),
    ];
    for (grund, p, g) in &falsch {
        schreiben(&w, "etc/passwd", p.as_bytes(), 0o644);
        schreiben(&w, "etc/group", g.as_bytes(), 0o644);
        assert_eq!(z(&w), "ablage", "{grund}");
        assert!(ablage_zeile(&w), "{grund}: the line pruef.copilot_ablage");
    }
    schreiben(&w, "etc/passwd", passwd.as_bytes(), 0o644);
    schreiben(&w, "etc/group", group.as_bytes(), 0o644);
    assert_eq!(z(&w), "ok");
    // o+w never, also with the private group; `geheim` stays exactly 0700
    for ebene in &EBENEN[..4] {
        for modus in [0o777, 0o757] {
            fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(modus)).expect("mode");
            assert_eq!(z(&w), "ablage", "{ebene} {modus:o}");
            // o+w gets no remedy with chmod g-w, and the private group is no remedy either
            assert!(
                lage_mit(&w, &sys, Some("anna")).copilot_gruppe.is_empty(),
                "{ebene} {modus:o}"
            );
        }
        fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(0o775)).expect("mode");
    }
    for modus in [0o770, 0o750] {
        fs::set_permissions(w.join(EBENEN[4]), fs::Permissions::from_mode(modus)).expect("mode");
        assert_eq!(z(&w), "ablage", "geheim {modus:o}");
    }
    fs::set_permissions(w.join(EBENEN[4]), fs::Permissions::from_mode(0o700)).expect("mode");
    assert_eq!(z(&w), "ok");
    // a group file that cannot be read (missing, a folder) allows no group write
    fs::remove_file(w.join("etc/group")).expect("remove");
    assert_eq!(z(&w), "ablage", "group missing");
    fs::create_dir(w.join("etc/group")).expect("folder");
    assert_eq!(z(&w), "ablage", "group is a folder");
    fs::remove_dir(w.join("etc/group")).expect("remove");
    schreiben(&w, "etc/group", group.as_bytes(), 0o644);
    assert_eq!(z(&w), "ok");
    // without group write the levels need no group file
    for ebene in &EBENEN[..4] {
        fs::set_permissions(w.join(ebene), fs::Permissions::from_mode(0o700)).expect("mode");
    }
    fs::remove_file(w.join("etc/group")).expect("remove");
    assert_eq!(z(&w), "ok", "0700 without a group file");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn der_alte_ort_der_anmeldung_wird_gemeldet_und_nie_gelesen() {
    let w = eigener_ordner("alter-ort");
    nutzerdaten(&w, true);
    let uid = eigene_uid();
    let sys = attrappe_ok(uid);
    assert!(!lage_mit(&w, &sys, Some("anna")).copilot_alt);
    let alt = "var/lib/werkbank/anna/copilot.schluessel";
    schreiben(&w, alt, b"x\n", 0o000);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert!(lage.copilot_alt, "in any state, also unreadable");
    assert_eq!(
        lage.copilot, "ok",
        "the new place counts for the check copilot"
    );
    let r = bewerte(&lage);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.copilot_alter_ort: ")),
        "{:?}",
        r.zeilen
    );
    fs::remove_file(w.join(alt)).expect("remove");
    symlink(w.join("nirgends"), w.join(alt)).expect("link");
    assert!(
        lage_mit(&w, &sys, Some("anna")).copilot_alt,
        "a dangling link counts"
    );
    assert!(
        !lage_mit(&w, &sys, None).copilot_alt,
        "without a user there is no place"
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_anmeldedatei_der_copilot_cli_wird_nach_art_eigentuemer_modus_leere_und_form_beurteilt() {
    let w = eigener_ordner("copilot");
    nutzerdaten(&w, true);
    let pfad = w.join(ANMELDUNG);
    let uid = eigene_uid();
    let sys = attrappe_ok(uid);
    let z = |w: &Path| lage_mit(w, &sys, Some("anna")).copilot;
    assert_eq!(z(&w), "ok");
    // The form (finding F11, the form of the holder): the value of 1 to 12288 characters from `!` to `~` and exactly one LF.
    let lang = "a".repeat(12_288);
    for (inhalt, erwartet) in [
        (b"x\n".to_vec(), "ok"),
        (b"x".to_vec(), "form"),
        (format!("{lang}\n").into_bytes(), "ok"),
        (lang.clone().into_bytes(), "form"),
        (format!("{lang}b\n").into_bytes(), "form"),
        // a value of the full length with one byte after its LF: the read takes one byte more than a whole file, so it
        // sees the byte and the form fails
        (format!("{lang}\n\n").into_bytes(), "form"),
        ("a".repeat(4097).into_bytes(), "form"),
        (format!("{}\n", "a".repeat(4097)).into_bytes(), "ok"),
        (b"zwei\nzeilen\n".to_vec(), "form"),
        (b"mit leerzeichen".to_vec(), "form"),
        (b"\n".to_vec(), "form"),
        (b"x\n\n".to_vec(), "form"),
        (b"x\r\n".to_vec(), "form"),
        ("umlaut-\u{e4}".as_bytes().to_vec(), "form"),
        (b"tab\tx".to_vec(), "form"),
    ] {
        fs::write(&pfad, &inhalt).expect("write");
        assert_eq!(z(&w), erwartet, "{:?}", String::from_utf8_lossy(&inhalt));
    }
    fs::write(&pfad, b"x\n").expect("write");
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o644)).expect("mode");
    assert_eq!(z(&w), "modus");
    fs::set_permissions(&pfad, fs::Permissions::from_mode(0o600)).expect("mode");
    fs::write(&pfad, b"").expect("empty");
    assert_eq!(z(&w), "leer");
    fs::remove_file(&pfad).expect("remove");
    assert_eq!(z(&w), "fehlt");
    fs::create_dir(&pfad).expect("dir");
    assert_eq!(z(&w), "art");
    fs::remove_dir(&pfad).expect("dir");
    schreiben(&w, ANMELDUNG, b"x", 0o600);
    assert_eq!(
        lage_mit(&w, &attrappe_ok(uid + 1), Some("anna")).copilot,
        "ablage",
        "a store of another owner is refused before the file"
    );
    assert_eq!(
        lage_mit(&w, &sys, None).copilot,
        "nicht_pruefbar",
        "without a user nothing can be checked"
    );
    for a in sys.aufrufe.borrow().iter() {
        assert!(!a.contains("copilot"), "never in a command: {a}");
    }
    fs::remove_dir_all(&w).ok();
}

#[test]
fn der_nutzerordner_und_der_vault_haben_genau_den_modus_0700() {
    let w = eigener_ordner("ordner");
    nutzerdaten(&w, false);
    let sys = attrappe_ok(eigene_uid());
    let l = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(l.nutzerordner, "rechte");
    fs::remove_dir_all(w.join("var/lib/werkbank/anna/vorfuehr-vault")).expect("remove");
    assert_eq!(lage_mit(&w, &sys, Some("anna")).vault, "fehlt");
    schreiben(&w, "var/lib/werkbank/anna/vorfuehr-vault", b"datei", 0o600);
    assert_eq!(lage_mit(&w, &sys, Some("anna")).vault, "kein_ordner");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_einstellungen_haben_nur_die_ersten_beiden_stufen_von_vertrag_2() {
    let w = eigener_ordner("einst");
    nutzerdaten(&w, true);
    let sys = attrappe_ok(eigene_uid());
    let e = |inhalt: &[u8]| {
        schreiben(
            &w,
            "var/lib/werkbank/anna/einstellungen.json",
            inhalt,
            0o600,
        );
        let l = lage_mit(&w, &sys, Some("anna")).einstellungen;
        (l.zustand, l.code)
    };
    assert_eq!(e(b"{\"a\":1}").0, "ok");
    assert_eq!(
        e(b"{\"a\":1,\"a\":2}"),
        ("ungueltig".into(), Some("einst.json_ungueltig".into()))
    );
    assert_eq!(
        e(b"\xef\xbb\xbf{}").1.as_deref(),
        Some("einst.json_ungueltig")
    );
    assert_eq!(e(b"[]").1.as_deref(), Some("einst.json_ungueltig"));
    assert_eq!(e(&vec![b' '; 65_537]).1.as_deref(), Some("einst.zu_gross"));
    assert_eq!(
        e(&vec![b' '; 65_536]).1.as_deref(),
        Some("einst.json_ungueltig"),
        "65536 bytes are within the size"
    );
    fs::remove_file(w.join("var/lib/werkbank/anna/einstellungen.json")).expect("remove");
    assert_eq!(
        lage_mit(&w, &sys, Some("anna")).einstellungen.zustand,
        "fehlt"
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn der_paketstand_sieht_fehlende_abweichende_und_fremde_dateien() {
    let w = eigener_ordner("paketstand");
    baum(&w, "1.2.3", true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    fs::remove_file(w.join("usr/bin/werkbank-pruefen")).expect("remove");
    schreiben(&w, "usr/lib/werkbank/rangkern", b"anders", 0o755);
    schreiben(
        &w,
        "usr/lib/werkbank/probelauf/__pycache__/x.pyc",
        b"x",
        0o644,
    );
    schreiben(&w, "usr/share/werkbank/\u{4e2d}.txt", b"x", 0o644);
    schreiben(&w, "usr/lib/werkbank/bwrap", b"bwrap", 0o755);
    let sys = Attrappe {
        antworten: vec![("dpkg-query", "werkbank", Some((0, "9.9.9".to_owned())))],
        aufrufe: RefCell::new(Vec::new()),
    };
    let p = lage_mit(&w, &sys, None).paketstand;
    assert!(p.testbau && p.version_abweichend);
    let mut d = p.dateien.clone();
    d.sort();
    assert_eq!(
        d,
        vec![
            ("usr/bin/werkbank-pruefen".to_owned(), Abweichung::Fehlt),
            (
                "usr/lib/werkbank/probelauf/__pycache__/x.pyc".to_owned(),
                Abweichung::Fremd
            ),
            (
                "usr/lib/werkbank/rangkern".to_owned(),
                Abweichung::Abweichend
            ),
            ("usr/share/werkbank/?.txt".to_owned(), Abweichung::Fremd),
        ]
    );
    let zeilen = bewerte(&lage_mit(&w, &sys, None)).zeilen;
    assert!(zeilen.iter().all(|z| z.is_ascii() && z.len() <= 200));
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ohne_dpkg_antwort_ist_der_paketstand_nicht_pruefbar() {
    let w = eigener_ordner("dpkg");
    baum(&w, "1.2.3", false);
    let sys = Attrappe {
        antworten: vec![],
        aufrufe: RefCell::new(Vec::new()),
    };
    assert_eq!(
        lage_mit(&w, &sys, None).paketstand.manifest,
        "nicht_pruefbar"
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_ungueltiges_oder_fehlendes_manifest_steht_im_paketstand() {
    let w = eigener_ordner("manifest");
    let sys = attrappe_ok(0);
    assert_eq!(lage_mit(&w, &sys, None).paketstand.manifest, "fehlt");
    schreiben(&w, "usr/share/werkbank/manifest.json", b"{}", 0o644);
    assert_eq!(lage_mit(&w, &sys, None).paketstand.manifest, "ungueltig");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_dienste_werden_aus_loadstate_und_activestate_gelesen() {
    let w = eigener_ordner("dienste");
    let zustand = |stdout: &str, rc: i32| {
        let s = Attrappe {
            antworten: vec![("systemctl", ".service", Some((rc, stdout.to_owned())))],
            aufrufe: RefCell::new(Vec::new()),
        };
        let l = lage_mit(&w, &s, Some("anna"));
        let aufruf = s
            .aufrufe
            .borrow()
            .iter()
            .find(|a| a.starts_with("systemctl"))
            .cloned()
            .expect("call");
        assert!(aufruf.contains("--user --machine=anna@ show"), "{aufruf}");
        let namen: Vec<&str> = l.dienste.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            namen,
            [
                "werkbank-kern.service",
                "werkbank-bruecke.service",
                "wb-halter.service"
            ],
            "three units, the holder after the bridge"
        );
        assert_eq!(
            s.aufrufe
                .borrow()
                .iter()
                .filter(|a| a.starts_with("systemctl"))
                .count(),
            3
        );
        assert!(
            s.aufrufe
                .borrow()
                .iter()
                .any(|a| a.ends_with("-- wb-halter.service"))
        );
        l.dienste[0].1.clone()
    };
    assert_eq!(zustand("LoadState=loaded\nActiveState=active\n", 0), "ok");
    assert_eq!(
        zustand("LoadState=loaded\nActiveState=inactive\n", 0),
        "inaktiv"
    );
    assert_eq!(
        zustand("LoadState=loaded\nActiveState=failed\n", 0),
        "fehlgeschlagen"
    );
    assert_eq!(
        zustand("LoadState=not-found\nActiveState=inactive\n", 0),
        "fehlt"
    );
    assert_eq!(zustand("", 1), "nicht_pruefbar");
    assert_eq!(zustand("Unsinn\n", 0), "nicht_pruefbar");
    fs::remove_dir_all(&w).ok();
}

fn apparmor_baum(w: &Path, form_b: bool, sperre: bool, geladen: &str) {
    schreiben(w, "usr/bin/bwrap", b"bwrap", 0o755);
    let (datei, text) = if form_b {
        (
            PROFIL_B,
            "profile werkbank-bwrap /usr/lib/werkbank/bwrap {\n  userns,\n}\n",
        )
    } else {
        (
            PROFIL_A,
            "profile werkbank-einschluss /usr/lib/werkbank/werkbank-einschluss {\n  include <abstractions/base>\n}\nprofile werkbank-einschluss-bwrap flags=(attach_disconnected,mediate_deleted) {\n  allow userns,\n}\nprofile werkbank-einschluss-kind flags=(attach_disconnected,mediate_deleted) {\n  allow userns,\n}\n",
        )
    };
    schreiben(w, datei, text.as_bytes(), 0o644);
    schreiben(
        w,
        "proc/sys/kernel/apparmor_restrict_unprivileged_userns",
        if sperre { b"1\n" } else { b"0\n" },
        0o644,
    );
    schreiben(
        w,
        "sys/kernel/security/apparmor/profiles",
        geladen.as_bytes(),
        0o644,
    );
}

fn apparmor(w: &Path, antworten: Vec<Antwort>) -> String {
    let s = Attrappe {
        antworten,
        aufrufe: RefCell::new(Vec::new()),
    };
    lage_mit(w, &s, None).apparmor
}

const EIGENE_A: &str = "werkbank-einschluss (enforce)\nwerkbank-einschluss-bwrap (enforce)\nwerkbank-einschluss-kind (enforce)\n";

#[test]
fn das_apparmor_profil_in_form_a_unter_aktiver_sperre() {
    let w = eigener_ordner("aa-a");
    apparmor_baum(&w, false, true, EIGENE_A);
    // The system `bwrap` must fail for the unprivileged user; the probe of form A is the starter with `selbsttest`.
    let scheitert = ("setpriv", "/usr/bin/bwrap", Some((1, String::new())));
    let probe_ok = (
        "setpriv",
        "/usr/lib/werkbank/werkbank-einschluss selbsttest",
        Some((0, String::new())),
    );
    let probe_rot = (
        "setpriv",
        "/usr/lib/werkbank/werkbank-einschluss selbsttest",
        Some((1, String::new())),
    );
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
        "nicht_pruefbar",
        "without the starter in the tree the probe cannot run"
    );
    schreiben(&w, STARTER, b"starter", 0o755);
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
        "ok"
    );
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_rot]),
        "probelauf"
    );
    assert_eq!(
        apparmor(&w, vec![probe_ok.clone()]),
        "nicht_pruefbar",
        "a system bwrap check that did not run is not a pass"
    );
    let frei = ("setpriv", "/usr/bin/bwrap", Some((0, String::new())));
    assert_eq!(
        apparmor(&w, vec![frei, probe_ok.clone()]),
        "system_bwrap_frei"
    );
    apparmor_baum(&w, false, true, "werkbank-einschluss (enforce)\n");
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
        "nicht_geladen"
    );
    for fremd in [
        "/usr/bin/bwrap (enforce)\n",
        "/usr/bin/* (enforce)\n",
        "/usr/lib/werkbank/werkbank-einschluss (enforce)\n",
        "/usr/lib/werkbank/** (enforce)\n",
    ] {
        apparmor_baum(&w, false, true, &format!("{EIGENE_A}{fremd}"));
        assert_eq!(
            apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
            "fremd",
            "{fremd}"
        );
    }
    // A loaded profile that is neither on `bwrap` nor on the starter is no foreign profile (a name with a path, a name with `*`).
    for harmlos in ["/usr/bin/anderes (enforce)\n", "* (enforce)\n"] {
        apparmor_baum(&w, false, true, &format!("{EIGENE_A}{harmlos}"));
        assert_eq!(
            apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
            "ok",
            "{harmlos}"
        );
    }
    fs::remove_dir_all(&w).ok();
}

#[test]
fn das_system_bwrap_wird_nach_dem_label_des_probeprozesses_beurteilt() {
    use werkbank_pruefen::sammeln::{Label, bwrap_label};
    for (ausgabe, erwartet) in [
        ("unpriv_bwrap (enforce)\n", Label::Ubuntu),
        ("bwrap (enforce)\n", Label::Ubuntu),
        ("bwrap//&unpriv_bwrap (enforce)\n", Label::Ubuntu),
        ("unpriv_bwrap\n", Label::Ubuntu),
        ("unconfined\n", Label::Frei),
        ("", Label::Frei),
        ("\n", Label::Frei),
        ("werkbank-einschluss-bwrap (enforce)\n", Label::Frei),
        ("bwrap//&werkbank-einschluss-kind (enforce)\n", Label::Frei),
        ("firmenprofil (enforce)\n", Label::Fremd),
        ("bwrap//&firmenprofil (enforce)\n", Label::Fremd),
    ] {
        assert_eq!(bwrap_label(ausgabe), erwartet, "{ausgabe:?}");
    }
    let w = eigener_ordner("aa-ubuntu");
    apparmor_baum(&w, false, true, EIGENE_A);
    schreiben(&w, STARTER, b"starter", 0o755);
    let probe_ok = (
        "setpriv",
        "/usr/lib/werkbank/werkbank-einschluss selbsttest",
        Some((0, String::new())),
    );
    let system = |rc: i32, label: &str| {
        let s = Attrappe {
            antworten: vec![
                ("setpriv", "/usr/bin/bwrap", Some((rc, label.to_owned()))),
                probe_ok.clone(),
            ],
            aufrufe: RefCell::new(Vec::new()),
        };
        let l = lage_mit(&w, &s, None);
        (l.apparmor, l.system_bwrap)
    };
    let (zustand, hinweis) = system(0, "unpriv_bwrap (enforce)\n");
    assert_eq!((zustand.as_str(), hinweis.as_str()), ("ok", "ubuntu"));
    let (zustand, hinweis) = system(0, "unconfined\n");
    assert_eq!(
        (zustand.as_str(), hinweis.as_str()),
        ("system_bwrap_frei", "gesperrt")
    );
    let (zustand, _) = system(0, "werkbank-einschluss-bwrap (enforce)\n");
    assert_eq!(zustand, "system_bwrap_frei");
    let (zustand, _) = system(0, "firmenprofil (enforce)\n");
    assert_eq!(zustand, "nicht_pruefbar");
    let (zustand, hinweis) = system(1, "");
    assert_eq!((zustand.as_str(), hinweis.as_str()), ("ok", "gesperrt"));
    // The note shows in the result and is no finding.
    let s = Attrappe {
        antworten: vec![
            (
                "setpriv",
                "/usr/bin/bwrap",
                Some((0, "unpriv_bwrap (enforce)\n".to_owned())),
            ),
            probe_ok,
        ],
        aufrufe: RefCell::new(Vec::new()),
    };
    let lage = lage_mit(&w, &s, None);
    let r = bewerte(&lage);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.hinweis_system_bwrap_ubuntu:")),
        "{:?}",
        r.zeilen
    );
    assert!(!r.zeilen.iter().any(|z| z.starts_with("pruef.apparmor_")));
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_geladenes_unconfined_profil_der_werkbank_ist_rot_und_geht_allem_vor() {
    let w = eigener_ordner("aa-unconfined");
    // Even a tree without `bwrap` and without the profile file reports it first.
    schreiben(
        &w,
        "sys/kernel/security/apparmor/profiles",
        b"werkbank-test (unconfined)\n",
        0o644,
    );
    assert_eq!(apparmor(&w, vec![]), "unconfined");
    schreiben(&w, STARTER, b"starter", 0o755);
    for geladen in [
        "werkbank-einschluss-bwrap (unconfined)\n",
        "/usr/lib/werkbank/anderes (unconfined)\n",
        "unpriv_bwrap (enforce)\nwerkbank-x (enforce)\nwerkbank-y (unconfined)\n",
    ] {
        apparmor_baum(&w, false, true, geladen);
        assert_eq!(apparmor(&w, vec![]), "unconfined", "{geladen}");
    }
    // Not of the product, or not in that mode: no finding of this kind.
    for geladen in [
        "fremdes-profil (unconfined)\n",
        "werkbank-einschluss (enforce)\n",
        "werkbank-einschluss (complain)\n",
    ] {
        apparmor_baum(&w, false, true, geladen);
        assert_ne!(apparmor(&w, vec![]), "unconfined", "{geladen}");
    }
    fs::remove_dir_all(&w).ok();
}

#[test]
fn das_apparmor_profil_in_form_b() {
    let w = eigener_ordner("aa-b");
    apparmor_baum(&w, true, true, "werkbank-bwrap (enforce)\n");
    schreiben(&w, "usr/lib/werkbank/bwrap", b"bwrap", 0o755);
    let scheitert = ("setpriv", "/usr/bin/bwrap", Some((1, String::new())));
    let probe_ok = (
        "setpriv",
        "/usr/lib/werkbank/bwrap",
        Some((0, String::new())),
    );
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
        "ok"
    );
    let probe_rot = (
        "setpriv",
        "/usr/lib/werkbank/bwrap",
        Some((1, String::new())),
    );
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_rot]),
        "probelauf"
    );
    schreiben(&w, "usr/lib/werkbank/bwrap", b"alt", 0o755);
    assert_eq!(
        apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
        "kopie_abweichend"
    );
    fs::remove_file(w.join("usr/lib/werkbank/bwrap")).expect("remove");
    assert_eq!(apparmor(&w, vec![scheitert, probe_ok]), "kopie_abweichend");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ohne_sperre_genuegt_der_probelauf_und_ohne_bwrap_oder_datei_ist_es_rot() {
    let w = eigener_ordner("aa-ohne");
    assert_eq!(apparmor(&w, vec![]), "bwrap_fehlt");
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    assert_eq!(apparmor(&w, vec![]), "datei_fehlt");
    apparmor_baum(&w, false, false, "");
    let ok = ("setpriv", "bwrap", Some((0, String::new())));
    assert_eq!(apparmor(&w, vec![ok]), "ok");
    assert_eq!(
        apparmor(&w, vec![("setpriv", "bwrap", Some((1, String::new())))]),
        "probelauf"
    );
    schreiben(&w, PROFIL_A, b"anders\n", 0o644);
    baum(&w, "1.2.3", false);
    schreiben(&w, PROFIL_A, b"anders\n", 0o644);
    assert_eq!(
        apparmor(
            &w,
            vec![("dpkg-query", "werkbank", Some((0, "1.2.3".into())))]
        ),
        "abweichend"
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn nutzername_und_anhang_und_kuerzen() {
    assert!(nutzer_gut("anna") && nutzer_gut("_x-1") && nutzer_gut(&"a".repeat(64)));
    for gut in [
        "max.muster",
        "max.muster@firma.example",
        "a..b",
        "a.",
        "max@example.org",
        &format!("a@{}", "d".repeat(190)),
    ] {
        assert!(nutzer_gut(gut), "{gut:?}");
    }
    for schlecht in [
        "",
        "Anna",
        "Max.Muster",
        "a b",
        "../x",
        ".max",
        ".",
        "..",
        "max/x",
        "-a",
        &"a".repeat(65),
        "a;b",
        "\u{e4}",
        "a@",
        "@a",
        "a@b@c",
        "a@b_c",
        "a@B",
        &format!("a@{}", "d".repeat(191)),
    ] {
        assert!(!nutzer_gut(schlecht), "{schlecht:?}");
    }
    assert!(anhang_trifft("/usr/bin/bwrap", "/usr/bin/bwrap"));
    assert!(anhang_trifft("/usr/bin/*", "/usr/bin/bwrap"));
    assert!(anhang_trifft("/usr/**", "/usr/bin/bwrap"));
    assert!(anhang_trifft("/usr/bin/bw*", "/usr/bin/bwrap"));
    assert!(anhang_trifft("*bwrap", "/usr/bin/bwrap"));
    assert!(!anhang_trifft("/usr/bin/other", "/usr/bin/bwrap"));
    assert!(!anhang_trifft("/usr/lib/*", "/usr/bin/bwrap"));
    assert!(!anhang_trifft("/usr/bin/bwrap*x", "/usr/bin/bwrap"));
    assert_eq!(kuerzen("a\u{e4}\tb"), "a??b");
    assert_eq!(kuerzen(&"x".repeat(300)).len(), 200);
}

#[test]
fn mehr_als_zwanzig_dateizeilen_werden_gezaehlt_und_sortiert() {
    let mut d: Vec<serde_json::Value> = (0..23)
        .map(|i| serde_json::json!({"pfad": format!("usr/lib/werkbank/f{:02}", 22 - i), "art": "fremd"}))
        .collect();
    d.push(serde_json::json!({"pfad": "usr/lib/werkbank/f00", "art": "fehlt"}));
    let lage = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": d}
    });
    let r = bewerte(&Lage::aus_json(&lage).expect("lage"));
    assert_eq!(r.rc, 1);
    assert_eq!(r.zeilen.len(), 22);
    assert_eq!(
        r.zeilen[0],
        "pruef.paketstand_datei_fehlt: Die Datei usr/lib/werkbank/f00 fehlt."
    );
    assert_eq!(
        r.zeilen[1],
        "pruef.paketstand_datei_fremd: Die Datei usr/lib/werkbank/f00 steht nicht im Manifest."
    );
    assert_eq!(
        r.zeilen[20],
        "pruef.paketstand_weitere: 4 weitere Dateien weichen ab."
    );
    assert_eq!(r.zeilen[21], "pruef.rot: 21 Befunde.");
}

#[test]
fn genau_zwanzig_dateizeilen_stehen_alle_ohne_weitere_zeile() {
    let d: Vec<serde_json::Value> = (0..20)
        .map(|i| serde_json::json!({"pfad": format!("usr/lib/werkbank/f{i:02}"), "art": "fremd"}))
        .collect();
    let lage = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": d}
    });
    let r = bewerte(&Lage::aus_json(&lage).expect("lage"));
    assert_eq!(r.zeilen.len(), 21, "{:?}", r.zeilen);
    assert_eq!(
        r.zeilen[19],
        "pruef.paketstand_datei_fremd: Die Datei usr/lib/werkbank/f19 steht nicht im Manifest."
    );
    assert_eq!(r.zeilen[20], "pruef.rot: 20 Befunde.");
}

#[test]
fn nicht_pruefbare_einstellungen_haben_ihren_satz() {
    let lage = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok",
        "einstellungen": {"zustand": "nicht_pruefbar"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []}
    });
    let r = bewerte(&Lage::aus_json(&lage).expect("lage"));
    assert!(
        r.zeilen.iter().any(|z| z
            == "pruef.einstellungen_nicht_pruefbar: Die Einstellungsdatei war nicht pruefbar."),
        "{:?}",
        r.zeilen
    );
}

#[test]
fn der_code_ungueltiger_einstellungen_hat_die_form_einst_kleinbuchstaben() {
    let lage = |code: &str| {
        Lage::aus_json(&serde_json::json!({
            "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok",
            "einstellungen": {"zustand": "ungueltig", "code": code},
            "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
            "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []}
        }))
        .is_ok()
    };
    assert!(lage("einst.json_ungueltig"));
    assert!(lage(&format!("einst.{}", "a".repeat(64))));
    for falsch in [
        "einst.".to_owned(),
        "einst.Gross".to_owned(),
        "einst.a-b".to_owned(),
        format!("einst.{}", "a".repeat(65)),
        "json_ungueltig".to_owned(),
    ] {
        assert!(!lage(&falsch), "{falsch:?}");
    }
}

#[test]
fn das_echte_system_gibt_code_und_beide_ausgaben_eines_beendeten_programms() {
    let aus = Echt
        .befehl(
            "sh",
            &["-c", "printf aus; printf fehler >&2; exit 3"],
            Duration::from_secs(10),
        )
        .expect("the program ended");
    assert_eq!(
        aus,
        Ausgabe {
            rc: Some(3),
            stdout: "aus".to_owned(),
            stderr: "fehler".to_owned(),
            stdout_gekuerzt: false,
            stderr_gekuerzt: false,
        }
    );
}

/// A program that writes more than a pipe holds (64 KiB) to both outputs ends without waiting for a reader until the limit.
/// The result holds each output up to its limit and says that it was cut; below the limit nothing is cut.
#[test]
fn das_echte_system_liest_viel_ausgabe_waehrend_das_programm_laeuft() {
    let frist = Duration::from_secs(5);
    // 2 MiB of `a` lines on stdout and 200 KiB of `b` lines on stderr, then exit code 4.
    let viel = "yes a | head -c 2097152; yes b | head -c 204800 >&2; exit 4";
    let start = std::time::Instant::now();
    let aus = Echt
        .befehl("sh", &["-c", viel], frist)
        .expect("the program ended before the limit");
    assert!(start.elapsed() < frist, "{:?}", start.elapsed());
    assert_eq!(aus.rc, Some(4));
    assert_eq!(aus.stdout.len(), STDOUT_GRENZE);
    assert_eq!(aus.stdout, "a\n".repeat(STDOUT_GRENZE / 2));
    assert!(aus.stdout_gekuerzt);
    assert_eq!(aus.stderr, "b\n".repeat(STDERR_GRENZE / 2));
    assert!(aus.stderr_gekuerzt);

    // 100 KiB on each: more than a pipe holds, below the limit of stdout, above the limit of stderr.
    let mittel = "yes a | head -c 102400; yes b | head -c 102400 >&2";
    let aus = Echt
        .befehl("sh", &["-c", mittel], frist)
        .expect("the program ended before the limit");
    assert_eq!(aus.rc, Some(0));
    assert_eq!(aus.stdout, "a\n".repeat(102_400 / 2));
    assert!(!aus.stdout_gekuerzt);
    assert_eq!(aus.stderr, "b\n".repeat(STDERR_GRENZE / 2));
    assert!(aus.stderr_gekuerzt);
}

#[test]
fn das_echte_system_beendet_ein_programm_nach_der_frist() {
    let start = std::time::Instant::now();
    assert_eq!(
        Echt.befehl("sleep", &["5"], Duration::from_millis(200)),
        None
    );
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "the limit ends the program"
    );
    assert_eq!(
        Echt.befehl("programm-das-es-nicht-gibt", &[], Duration::from_secs(1)),
        None
    );
}

#[test]
fn die_abweichungen_haben_die_namen_der_faelle() {
    assert_eq!(Abweichung::Fehlt.name(), "fehlt");
    assert_eq!(Abweichung::Abweichend.name(), "abweichend");
    assert_eq!(Abweichung::Fremd.name(), "fremd");
}

#[test]
fn eine_lage_mit_unbekanntem_zustand_wird_abgelehnt() {
    let gut = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []}
    });
    assert!(Lage::aus_json(&gut).is_ok());
    // the paths of the remedy (addendum 1, 28.11.2026): up to four absolute paths of up to 1024 bytes
    let mut vier = gut.clone();
    vier["copilot_gruppe"] =
        serde_json::json!(["/a", "/b c", "/\u{e4}", format!("/{}", "a".repeat(1023))]);
    assert_eq!(Lage::aus_json(&vier).expect("four").copilot_gruppe.len(), 4);
    assert!(
        Lage::aus_json(&gut).expect("gut").copilot_gruppe.is_empty(),
        "absent is empty"
    );
    for (feld, wert) in [
        ("apparmor", serde_json::json!("gelb")),
        ("vault", serde_json::json!("x")),
        ("plattform", serde_json::json!("windows")),
        ("stelle", serde_json::json!("vielleicht")),
        ("konten", serde_json::json!(-1)),
        ("einstellungen", serde_json::json!({"zustand": "ungueltig"})),
        (
            "einstellungen",
            serde_json::json!({"zustand": "ok", "code": "einst.x"}),
        ),
        (
            "einstellungen",
            serde_json::json!({"zustand": "ungueltig", "code": "A B"}),
        ),
        (
            "dienste",
            serde_json::json!([{"name": "andere.service", "zustand": "ok"}]),
        ),
        (
            "dienste",
            serde_json::json!([{"name": "werkbank-kern.service", "zustand": "kaputt"}]),
        ),
        (
            "paketstand",
            serde_json::json!({"manifest": "ok", "bau": "x", "version": "gleich", "dateien": []}),
        ),
        (
            "paketstand",
            serde_json::json!({"manifest": "ok", "bau": "test", "version": "x", "dateien": []}),
        ),
        (
            "paketstand",
            serde_json::json!({"manifest": "kaputt", "bau": "test", "version": "gleich", "dateien": []}),
        ),
        (
            "paketstand",
            serde_json::json!({"manifest": "ok", "bau": "test", "version": "gleich", "dateien": [{"pfad": "", "art": "fremd"}]}),
        ),
        (
            "paketstand",
            serde_json::json!({"manifest": "ok", "bau": "test", "version": "gleich", "dateien": [{"pfad": "a", "art": "x"}]}),
        ),
        ("copilot_gruppe", serde_json::json!("/a")),
        (
            "copilot_gruppe",
            serde_json::json!(["/a", "/b", "/c", "/d", "/e"]),
        ),
        ("copilot_gruppe", serde_json::json!(["a"])),
        ("copilot_gruppe", serde_json::json!([7])),
        ("copilot_gruppe", serde_json::json!(["/a\nb"])),
        (
            "copilot_gruppe",
            serde_json::json!([format!("/{}", "a".repeat(1024))]),
        ),
    ] {
        let mut l = gut.clone();
        l[feld] = wert.clone();
        assert!(Lage::aus_json(&l).is_err(), "{feld} = {wert}");
    }
}

#[test]
fn der_zustand_von_ubuntus_profil_steht_in_beiden_faellen_da() {
    let w = eigener_ordner("aa-ubuntu-profil");
    schreiben(&w, STARTER, b"starter", 0o755);
    let probe_ok = (
        "setpriv",
        "/usr/lib/werkbank/werkbank-einschluss selbsttest",
        Some((0, String::new())),
    );
    let ubuntu = "bwrap (enforce)\nunpriv_bwrap (enforce)\n";
    // (profiles file, label of the probe child, expected state)
    let faelle: [(&str, &str, &str); 5] = [
        // S1: loaded, and the system bwrap is open through it.
        (ubuntu, "bwrap//&unpriv_bwrap (enforce)\n", "geladen"),
        // S0: not loaded, and the probe of the system bwrap fails.
        ("", "", "entladen"),
        // One of the two labels is enough.
        ("unpriv_bwrap (enforce)\n", "", "geladen"),
        ("bwrap (enforce)\n", "", "geladen"),
        // A label that only contains the name does not count.
        ("meinbwrap (enforce)\nbwrap2 (enforce)\n", "", "entladen"),
    ];
    for (n, (profile, label, zustand)) in faelle.iter().enumerate() {
        apparmor_baum(&w, false, true, &format!("{EIGENE_A}{profile}"));
        let rc = i32::from(label.is_empty());
        let s = Attrappe {
            antworten: vec![
                ("setpriv", "/usr/bin/bwrap", Some((rc, (*label).to_owned()))),
                probe_ok.clone(),
            ],
            aufrufe: RefCell::new(Vec::new()),
        };
        let lage = lage_mit(&w, &s, None);
        assert_eq!(lage.ubuntu_profil, *zustand, "case {n}");
        let r = bewerte(&lage);
        let ort = |satz: &str| r.zeilen.iter().position(|z| z.starts_with(satz));
        let gel = ort("pruef.hinweis_ubuntu_profil_geladen:");
        let ent = ort("pruef.hinweis_ubuntu_profil_entladen:");
        let sys = ort("pruef.hinweis_system_bwrap_ubuntu:");
        // Exactly one state line; the note on the system bwrap only in S1 (case 0) and after the state line.
        assert_eq!(gel.is_some(), *zustand == "geladen", "case {n}");
        assert_eq!(ent.is_some(), *zustand == "entladen", "case {n}");
        assert_eq!(sys.is_some(), n == 0, "case {n}");
        if n == 0 {
            assert!(gel < sys, "{:?}", r.zeilen);
        }
        // The state line is no finding: the count in `pruef.rot` does not include it.
        let befunde = r
            .zeilen
            .iter()
            .filter(|z| !z.starts_with("pruef.hinweis_") && !z.starts_with("pruef.rot"))
            .count();
        let rot = r
            .zeilen
            .iter()
            .find(|z| z.starts_with("pruef.rot: "))
            .cloned();
        assert_eq!(
            rot,
            Some(format!("pruef.rot: {befunde} Befunde.")),
            "case {n}"
        );
    }
    // Lock off: no line. Unreadable list: no line.
    apparmor_baum(&w, false, false, &format!("{EIGENE_A}{ubuntu}"));
    let s = Attrappe {
        antworten: vec![probe_ok.clone()],
        aufrufe: RefCell::new(Vec::new()),
    };
    assert_eq!(lage_mit(&w, &s, None).ubuntu_profil, "");
    apparmor_baum(&w, false, true, "");
    fs::remove_file(w.join("sys/kernel/security/apparmor/profiles")).expect("remove");
    assert_eq!(lage_mit(&w, &s, None).ubuntu_profil, "");
    fs::remove_dir_all(&w).ok();
}

/// The tree of a call without root: a manifest, the user folder of `anna`, the starter and the files of the profile.
fn lage_ohne_root(w: &Path, system: &Attrappe, nutzer: Option<&str>) -> Lage {
    Umgebung {
        wurzel: w.to_path_buf(),
        nutzer: nutzer.map(str::to_owned),
        root: false,
        system,
    }
    .lage()
}

#[test]
fn ohne_root_ist_der_nutzer_der_der_echten_kennung_und_sudo_user_gilt_nicht() {
    let w = eigener_ordner("aufrufer");
    schreiben(
        &w,
        "etc/passwd",
        b"root:x:0:0:root:/root:/bin/bash\nanna:x:1000:1000:Anna:/srv/beispiel/anna:/bin/bash\nBad:x:1001:1001::/h:/bin/sh\nkurz:x:7\n",
        0o644,
    );
    // Without root: the user of the real id; `SUDO_USER` is ignored, even with a good name.
    assert_eq!(
        aufrufer(Some("root"), Some(1000), &w),
        (Some("anna".to_owned()), false)
    );
    assert_eq!(
        aufrufer(None, Some(1000), &w),
        (Some("anna".to_owned()), false)
    );
    // With `sudo` (real id 0): the user that called it, if the name is good.
    assert_eq!(
        aufrufer(Some("anna"), Some(0), &w),
        (Some("anna".to_owned()), true)
    );
    assert_eq!(aufrufer(None, Some(0), &w), (None, true));
    assert_eq!(aufrufer(Some("Anna X"), Some(0), &w), (None, true));
    // An id that is not in `passwd`, a name that is no user name, a short line and an unknown id: no user, never root.
    assert_eq!(aufrufer(None, Some(4242), &w), (None, false));
    assert_eq!(aufrufer(None, Some(1001), &w), (None, false));
    assert_eq!(aufrufer(None, Some(7), &w), (None, false));
    assert_eq!(aufrufer(Some("anna"), None, &w), (None, false));
    // Without `passwd` there is no name.
    fs::remove_file(w.join("etc/passwd")).expect("remove");
    assert_eq!(aufrufer(None, Some(1000), &w), (None, false));
    fs::remove_dir_all(&w).ok();
}

#[cfg(not(target_os = "linux"))]
#[test]
fn ohne_proc_ist_die_kennung_unbekannt_und_jede_pruefung_nicht_pruefbar() {
    // macOS has no `/proc/self/status`: no id, so neither root nor a user (fail closed).
    assert_eq!(reale_uid(), None);
    assert_eq!(
        aufrufer(Some("anna"), reale_uid(), Path::new("/")),
        (None, false)
    );
}

#[cfg(target_os = "linux")]
#[test]
fn die_echte_kennung_dieses_prozesses_wird_gelesen() {
    // The test process is no root process in the contract's sense only when its id is not 0; the value must agree with the
    // owner of a file this process makes.
    assert_eq!(reale_uid(), Some(eigene_uid()));
}

fn attrappe_ohne_root(system: Vec<Antwort>) -> Attrappe {
    let mut antworten = vec![
        ("id", "-u", Some((0, format!("{}\n", eigene_uid())))),
        ("id", "-g", Some((0, "1000\n".to_owned()))),
        ("dpkg-query", "werkbank", Some((0, "1.2.3".to_owned()))),
        ("systemctl", ".service", Some((0, ZEIGEN_AKTIV.to_owned()))),
        ("journalctl", "wb-halter", Some((0, String::new()))),
        rollenprogramm_gut(),
    ];
    antworten.extend(system);
    Attrappe {
        antworten,
        aufrufe: RefCell::new(Vec::new()),
    }
}

#[test]
fn ohne_root_laufen_die_sonden_direkt_und_die_dienste_fragen_die_eigene_verwaltung() {
    // Lock off: the probe is `bwrap` itself, started directly (no `setpriv`).
    let w = eigener_ordner("ohne-root");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let s = attrappe_ohne_root(vec![(
        "/usr/bin/bwrap",
        "--unshare-user",
        Some((0, String::new())),
    )]);
    let lage = lage_ohne_root(&w, &s, Some("anna"));
    let aufrufe = s.aufrufe.borrow().clone();
    assert!(
        aufrufe.iter().all(|a| !a.starts_with("setpriv")),
        "{aufrufe:?}"
    );
    assert!(
        aufrufe
            .iter()
            .any(|a| a.starts_with("/usr/bin/bwrap --unshare-user")),
        "{aufrufe:?}"
    );
    let dienst = aufrufe
        .iter()
        .find(|a| a.starts_with("systemctl"))
        .expect("systemctl call");
    assert!(dienst.starts_with("systemctl --user show "), "{dienst}");
    assert!(!dienst.contains("--machine"), "{dienst}");
    assert!(lage.ohne_root);
    assert_eq!(lage.apparmor, "ok");
    assert!(lage.dienste.iter().all(|(_, z)| z == "ok"));
    // The key file and the sign-in file are the user's own and readable: no line for them.
    assert_eq!(lage.schluessel, "ok");
    assert_eq!(lage.copilot, "ok");
    assert!(!lage.nicht_pruefbar());
    let r = bewerte(&lage);
    assert_eq!(
        (r.rc, r.zeilen),
        (0, vec!["pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()])
    );
    fs::remove_dir_all(&w).ok();

    // Lock on: the probe is the starter with `selbsttest`, started directly; the system `bwrap` is tried directly too.
    let w = eigener_ordner("ohne-root-sperre");
    apparmor_baum(&w, false, true, EIGENE_A);
    schreiben(&w, STARTER, b"starter", 0o755);
    let s = attrappe_ohne_root(vec![
        ("/usr/bin/bwrap", "--unshare-user", Some((1, String::new()))),
        (
            "/usr/lib/werkbank/werkbank-einschluss",
            "selbsttest",
            Some((0, String::new())),
        ),
    ]);
    let lage = lage_ohne_root(&w, &s, Some("anna"));
    let aufrufe = s.aufrufe.borrow().clone();
    assert!(
        aufrufe.iter().all(|a| !a.starts_with("setpriv")),
        "{aufrufe:?}"
    );
    assert!(
        aufrufe
            .iter()
            .any(|a| a.starts_with("/usr/lib/werkbank/werkbank-einschluss selbsttest")),
        "{aufrufe:?}"
    );
    assert_eq!(lage.apparmor, "ok");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ohne_root_bleibt_eine_nicht_lesbare_pruefung_rot_mit_dem_hinweis_auf_sudo() {
    let w = eigener_ordner("ohne-root-rot");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    // The list of loaded profiles is not readable for a user: the lock is on and the list is missing, so the profile check
    // cannot be done.
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    schreiben(
        &w,
        "proc/sys/kernel/apparmor_restrict_unprivileged_userns",
        b"1\n",
        0o644,
    );
    let s = Attrappe {
        antworten: vec![
            ("id", "-u", Some((0, format!("{}\n", eigene_uid())))),
            ("id", "-g", Some((0, "1000\n".to_owned()))),
            ("dpkg-query", "werkbank", Some((0, "1.2.3".to_owned()))),
            ("systemctl", ".service", None),
        ],
        aufrufe: RefCell::new(Vec::new()),
    };
    let lage = lage_ohne_root(&w, &s, Some("anna"));
    assert_eq!(lage.apparmor, "nicht_pruefbar");
    assert!(lage.nicht_pruefbar());
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    let n = r
        .zeilen
        .iter()
        .filter(|z| !z.starts_with("pruef.hinweis_") && !z.starts_with("pruef.rot"))
        .count();
    let hinweis = r
        .zeilen
        .iter()
        .position(|z| z.starts_with("pruef.hinweis_sudo: "))
        .expect("the note on sudo");
    // The note stands just before the last line and does not count in it.
    assert_eq!(hinweis + 2, r.zeilen.len(), "{:?}", r.zeilen);
    assert_eq!(r.zeilen.last(), Some(&format!("pruef.rot: {n} Befunde.")));
    // As root the same finding carries no note: `sudo` would not help.
    let mut als_root = lage.clone();
    als_root.ohne_root = false;
    assert!(
        bewerte(&als_root)
            .zeilen
            .iter()
            .all(|z| !z.starts_with("pruef.hinweis_sudo"))
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ohne_root_kommt_der_zustand_von_ubuntus_profil_aus_der_probe_des_system_bwrap() {
    let w = eigener_ordner("ubuntu-profil-ohne-root");
    apparmor_baum(&w, false, true, "");
    // The list of profiles is not readable for a user.
    fs::remove_file(w.join("sys/kernel/security/apparmor/profiles")).expect("remove");
    let zustand = |antwort: Option<(i32, &str)>, root: bool| {
        let s = attrappe_ohne_root(vec![(
            "/usr/bin/bwrap",
            "--unshare-user",
            antwort.map(|(rc, t)| (rc, t.to_owned())),
        )]);
        Umgebung {
            wurzel: w.clone(),
            nutzer: Some("anna".to_owned()),
            root,
            system: &s,
        }
        .lage()
        .ubuntu_profil
    };
    // Label of the child with `bwrap` or `unpriv_bwrap`: loaded (S1).
    assert_eq!(
        zustand(Some((0, "bwrap//&unpriv_bwrap (enforce)\n")), false),
        "geladen"
    );
    assert_eq!(
        zustand(Some((0, "unpriv_bwrap (enforce)\n")), false),
        "geladen"
    );
    assert_eq!(zustand(Some((0, "bwrap\n")), false), "geladen");
    // The probe fails with the uid map error: not loaded (S0).
    assert_eq!(
        zustand(
            Some((1, "bwrap: setting up uid map: Permission denied\n")),
            false
        ),
        "entladen"
    );
    // Anything else says nothing: another label, no label, another error, no answer.
    assert_eq!(zustand(Some((0, "unconfined\n")), false), "");
    assert_eq!(zustand(Some((0, "meinbwrap (enforce)\n")), false), "");
    assert_eq!(zustand(Some((0, "")), false), "");
    assert_eq!(
        zustand(Some((1, "bwrap: No such file or directory\n")), false),
        ""
    );
    assert_eq!(zustand(None, false), "");
    // As root the list of profiles is the source, never the probe: unreadable list says nothing.
    assert_eq!(zustand(Some((0, "bwrap (enforce)\n")), true), "");
    // Lock off: no line, whatever the probe says.
    apparmor_baum(&w, false, false, "");
    fs::remove_file(w.join("sys/kernel/security/apparmor/profiles")).expect("remove");
    assert_eq!(zustand(Some((0, "bwrap (enforce)\n")), false), "");
    fs::remove_dir_all(&w).ok();
}

/// The line of `lauf.json` as `postinst` writes it (one line, closed form); only `ca_zulassung` varies.
fn lauf_json_text(ca: &str) -> String {
    format!(
        concat!(
            r#"{{"fassung":1,"einstellungen":"/srv/beispiel/e.json","vault":"/srv/beispiel/v","protokoll":"/srv/beispiel/p","zustand":"/srv/beispiel/z","#,
            r#""laufzeit":"/srv/beispiel/l","sitzungen":"/srv/beispiel/s","heim":"/srv/beispiel/h","path":"/usr/bin","#,
            r#""programme":{{"rangkern":"/srv/beispiel/r"}},"harness":{{"copilot":"/opt/c","pi":"/opt/p","opencode":"/opt/o"}},"programmordner":[],"#,
            r#""schluessel":{{"copilot":"/srv/beispiel/c","lokal":"/srv/beispiel/m"}},"ca_zulassung":"{}"}}"#,
            "\n"
        ),
        ca
    )
}

fn ca_lage(name: &str, schreibe: impl FnOnce(&Path)) -> (PathBuf, Lage) {
    let w = eigener_ordner(name);
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    schreibe(&w);
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    (w, lage)
}

#[test]
fn ohne_lauf_json_gibt_es_keine_ca_zeile() {
    let (w, lage) = ca_lage("ca-keine", |_| {});
    assert_eq!(lage.ca_zulassung, "");
    let r = bewerte(&lage);
    assert_eq!(
        (r.rc, r.zeilen),
        (0, vec!["pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()])
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn jeder_der_drei_werte_gibt_eine_eigene_zeile_und_rc_bleibt_null() {
    for (wert, zeile) in [
        (
            "offen",
            "pruef.hinweis_ca_offen: Die Zulassung der lokalen CA ist offen; die Cloud-Route ist gesperrt. Das ist kein Fehler der Installation.",
        ),
        (
            "abgelehnt",
            "pruef.hinweis_ca_abgelehnt: Die Zulassung der lokalen CA ist abgelehnt; die Cloud-Route ist gesperrt.",
        ),
        (
            "zugelassen",
            "pruef.hinweis_ca_zugelassen: Die Zulassung der lokalen CA ist erteilt; die Cloud-Route ist nicht gesperrt.",
        ),
    ] {
        let (w, lage) = ca_lage(&format!("ca-{wert}"), |w| {
            schreiben(
                w,
                "etc/werkbank/lauf.json",
                lauf_json_text(wert).as_bytes(),
                0o644,
            );
        });
        assert_eq!(lage.ca_zulassung, wert);
        let r = bewerte(&lage);
        assert_eq!(
            (r.rc, r.zeilen),
            (
                0,
                vec![
                    zeile.to_owned(),
                    "pruef.ok: Alle 8 Pruefungen bestanden.".to_owned()
                ]
            ),
            "{wert}"
        );
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn eine_lauf_json_ohne_klaren_wert_gilt_als_unbekannt_und_sperrt_die_cloud_route() {
    let gut = lauf_json_text("offen");
    let faelle: Vec<(&str, Vec<u8>)> = vec![
        ("kein-json", b"das ist kein json\n".to_vec()),
        ("wert-ja", gut.replace("\"offen\"", "\"ja\"").into_bytes()),
        (
            "wert-gross",
            gut.replace("\"offen\"", "\"Offen\"").into_bytes(),
        ),
        ("wert-zahl", gut.replace("\"offen\"", "1").into_bytes()),
        (
            "feld-fehlt",
            gut.replace("\"ca_zulassung\"", "\"ca_zulassung_x\"")
                .into_bytes(),
        ),
        ("leer", Vec::new()),
        (
            "zu-gross",
            format!("{}{}", gut.trim_end(), " ".repeat(70_000)).into_bytes(),
        ),
    ];
    for (name, inhalt) in faelle {
        let (w, lage) = ca_lage(&format!("ca-unbekannt-{name}"), |w| {
            schreiben(w, "etc/werkbank/lauf.json", &inhalt, 0o644);
        });
        assert_eq!(lage.ca_zulassung, "unbekannt", "{name}");
        let r = bewerte(&lage);
        assert_eq!(r.rc, 0, "{name}");
        assert!(
            r.zeilen
                .iter()
                .any(|z| z.starts_with("pruef.hinweis_ca_unbekannt: ")),
            "{name}"
        );
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn ein_verweis_oder_ein_ordner_statt_der_datei_gilt_als_unbekannt() {
    let (w, lage) = ca_lage("ca-verweis", |w| {
        schreiben(
            w,
            "ziel.json",
            lauf_json_text("zugelassen").as_bytes(),
            0o644,
        );
        fs::create_dir_all(w.join("etc/werkbank")).expect("folder");
        symlink(w.join("ziel.json"), w.join("etc/werkbank/lauf.json")).expect("link");
    });
    assert_eq!(lage.ca_zulassung, "unbekannt");
    fs::remove_dir_all(&w).ok();
    let (w, lage) = ca_lage("ca-ordner", |w| {
        fs::create_dir_all(w.join("etc/werkbank/lauf.json")).expect("folder");
    });
    assert_eq!(lage.ca_zulassung, "unbekannt");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_ca_zeile_zaehlt_nicht_als_befund_und_steht_nach_den_befunden() {
    let (w, lage) = ca_lage("ca-befund", |w| {
        schreiben(
            w,
            "etc/werkbank/lauf.json",
            lauf_json_text("offen").as_bytes(),
            0o644,
        );
        fs::remove_dir_all(w.join("var/lib/werkbank/anna/vorfuehr-vault")).expect("remove");
    });
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert_eq!(r.zeilen.len(), 3, "{:?}", r.zeilen);
    assert!(r.zeilen[0].starts_with("pruef.vault_fehlt: "));
    assert!(r.zeilen[1].starts_with("pruef.hinweis_ca_offen: "));
    assert_eq!(r.zeilen[2], "pruef.rot: 1 Befunde.");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn eine_lage_mit_unbekanntem_ca_wert_wird_abgelehnt() {
    let lage = |ca: serde_json::Value| {
        serde_json::json!({
            "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
            "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
            "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []},
            "ca_zulassung": ca
        })
    };
    for gut in ["zugelassen", "offen", "abgelehnt", "unbekannt"] {
        assert_eq!(
            Lage::aus_json(&lage(serde_json::json!(gut)))
                .expect("lage")
                .ca_zulassung,
            gut
        );
    }
    for schlecht in [
        serde_json::json!("ja"),
        serde_json::json!(""),
        serde_json::json!(1),
        serde_json::json!(null),
    ] {
        assert!(Lage::aus_json(&lage(schlecht)).is_err());
    }
}

/// `lauf.json` with the given `harness` object and `programmordner` list (JSON text); `heim` is `/srv/beispiel/h`.
fn lauf_json_mit(harness: &str, ordner: &str) -> String {
    lauf_json_text("offen")
        .replace(
            "\"harness\":{\"copilot\":\"/opt/c\",\"pi\":\"/opt/p\",\"opencode\":\"/opt/o\"}",
            &format!("\"harness\":{harness}"),
        )
        .replace(
            "\"programmordner\":[]",
            &format!("\"programmordner\":{ordner}"),
        )
}

#[test]
fn ein_doppelter_schluessel_ca_zulassung_gilt_wie_im_paket_als_offen_mit_eigener_zeile() {
    // alt (21.11. früh): ein doppelter Schlüssel war `unbekannt` (der Leser lehnte die Datei ab). Neu: `doppelt`, eigene Zeile; das Paket liest `offen`.
    let gut = lauf_json_text("offen");
    let doppelt = gut.replace(
        "\"fassung\":1",
        "\"ca_zulassung\":\"zugelassen\",\"fassung\":1",
    );
    // der Schlüsselname als Wert zählt auch (das Paket zählt den Text `"ca_zulassung"`)
    let als_wert = gut.replace("\"fassung\":1", "\"x\":\"ca_zulassung\",\"fassung\":1");
    for (name, inhalt) in [("doppelt", doppelt), ("als-wert", als_wert)] {
        let (w, lage) = ca_lage(&format!("ca-doppelt-{name}"), |w| {
            schreiben(w, "etc/werkbank/lauf.json", inhalt.as_bytes(), 0o644);
        });
        assert_eq!(lage.ca_zulassung, "doppelt", "{name}");
        let r = bewerte(&lage);
        assert_eq!(r.rc, 0, "{name}");
        assert!(
            r.zeilen
                .iter()
                .any(|z| z.starts_with("pruef.hinweis_ca_doppelt: ")),
            "{name}"
        );
        assert!(
            !r.zeilen
                .iter()
                .any(|z| z.starts_with("pruef.hinweis_ca_unbekannt")),
            "{name}"
        );
        fs::remove_dir_all(&w).ok();
    }
    // Gegenprobe: ein einfacher Schlüssel mit dem Wert `zugelassen` gibt `zugelassen`
    let (w, lage) = ca_lage("ca-doppelt-gegenprobe", |w| {
        schreiben(
            w,
            "etc/werkbank/lauf.json",
            lauf_json_text("zugelassen").as_bytes(),
            0o644,
        );
    });
    assert_eq!(lage.ca_zulassung, "zugelassen");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_programmordner_der_den_anmeldespeicher_beruehrt_ist_ein_befund_mit_festem_code() {
    for (name, ordner, soll) in [
        ("praefix", r#"["/srv/beispiel/h/.local"]"#, "verboten"),
        (
            "im-speicher",
            r#"["/srv/beispiel/h/.local/share/keyrings/x"]"#,
            "verboten",
        ),
        (
            "zweiter",
            r#"["/opt/pi","/srv/beispiel/h/.ssh"]"#,
            "verboten",
        ),
        (
            "paketwurzel",
            r#"["/srv/beispiel/h/.local/lib/node_modules/@scope/paket"]"#,
            "ok",
        ),
        ("leer", "[]", "ok"),
    ] {
        let text = lauf_json_mit("{}", ordner);
        let (w, lage) = ca_lage(&format!("progord-{name}"), |w| {
            schreiben(w, "etc/werkbank/lauf.json", text.as_bytes(), 0o644);
        });
        assert_eq!(lage.programmordner, soll, "{name}");
        let r = bewerte(&lage);
        if soll == "verboten" {
            assert_eq!(r.rc, 1, "{name}");
            assert!(
                r.zeilen
                    .iter()
                    .any(|z| z.starts_with("pruef.programmordner_verboten: ")),
                "{name}"
            );
        } else {
            assert!(
                !r.zeilen
                    .iter()
                    .any(|z| z.starts_with("pruef.programmordner_verboten")),
                "{name}"
            );
        }
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn ein_harness_der_nicht_in_lauf_json_steht_nennt_seinen_grund() {
    let text = lauf_json_mit(r#"{"copilot":"/opt/c","opencode":"/opt/o"}"#, "[]");
    let (w, lage) = ca_lage("harness-gruende", |w| {
        schreiben(w, "etc/werkbank/lauf.json", text.as_bytes(), 0o644);
    });
    // copilot steht in der Datei: keine Zeile; pi liegt nirgends: nicht gefunden
    assert_eq!(
        lage.harness,
        vec![("pi".to_owned(), "nicht_gefunden".to_owned())]
    );
    let r = bewerte(&lage);
    assert_eq!(r.rc, 0);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.hinweis_harness_nicht_gefunden: pi nicht gefunden in "))
    );
    assert!(!r.zeilen.iter().any(|z| z.contains("copilot nicht")));
    // ein Programm an einem gesuchten Ort, dessen echter Pfad im Arbeitsordner liegt: ausserhalb
    schreiben(&w, "srv/beispiel/h/projekt/pi", b"#!/bin/sh\n", 0o755);
    fs::create_dir_all(w.join("srv/beispiel/h/.local/bin")).expect("bin");
    symlink(
        w.join("srv/beispiel/h/projekt/pi"),
        w.join("srv/beispiel/h/.local/bin/pi"),
    )
    .expect("link");
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    assert_eq!(
        lage.harness,
        vec![("pi".to_owned(), "ausserhalb".to_owned())]
    );
    // ein echtes Programm unter .local, das die Datei nicht nennt: nicht eingetragen
    fs::remove_file(w.join("srv/beispiel/h/.local/bin/pi")).expect("rm");
    schreiben(&w, "srv/beispiel/h/.local/bin/pi", b"#!/bin/sh\n", 0o755);
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    assert_eq!(
        lage.harness,
        vec![("pi".to_owned(), "nicht_eingetragen".to_owned())]
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn opencode_hat_wie_die_anderen_harness_seinen_grund_und_seine_zeile() {
    let ohne = lauf_json_mit(r#"{"copilot":"/opt/c","pi":"/opt/p"}"#, "[]");
    let (w, lage) = ca_lage("harness-opencode", |w| {
        schreiben(w, "etc/werkbank/lauf.json", ohne.as_bytes(), 0o644);
    });
    // opencode steht nicht in der Datei und liegt nirgends: nicht gefunden, die Zeile nennt den Namen
    assert_eq!(
        lage.harness,
        vec![("opencode".to_owned(), "nicht_gefunden".to_owned())]
    );
    let r = bewerte(&lage);
    assert_eq!(r.rc, 0);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z
                .starts_with("pruef.hinweis_harness_nicht_gefunden: opencode nicht gefunden in ")),
        "{:?}",
        r.zeilen
    );
    // das Programm von npm unter dem Praefix .npm-global, die Datei nennt es nicht: nicht eingetragen
    let echt = "srv/beispiel/h/.npm-global/lib/node_modules/opencode-ai/bin/opencode.exe";
    schreiben(&w, echt, b"#!/bin/sh\n", 0o755);
    fs::create_dir_all(w.join("srv/beispiel/h/.npm-global/bin")).expect("bin");
    let verweis = w.join("srv/beispiel/h/.npm-global/bin/opencode");
    symlink(w.join(echt), &verweis).expect("link");
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    assert_eq!(
        lage.harness,
        vec![("opencode".to_owned(), "nicht_eingetragen".to_owned())]
    );
    assert!(bewerte(&lage).zeilen.iter().any(|z| z.starts_with(
        "pruef.hinweis_harness_nicht_eingetragen: opencode liegt an einem gesuchten Ort"
    )));
    // der echte Pfad im Arbeitsordner: ausserhalb
    fs::remove_file(&verweis).expect("rm");
    schreiben(&w, "srv/beispiel/h/projekt/opencode", b"#!/bin/sh\n", 0o755);
    symlink(w.join("srv/beispiel/h/projekt/opencode"), &verweis).expect("link");
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    assert_eq!(
        lage.harness,
        vec![("opencode".to_owned(), "ausserhalb".to_owned())]
    );
    // die Datei nennt opencode: keine Zeile, auch wenn das Programm daneben liegt
    schreiben(
        &w,
        "etc/werkbank/lauf.json",
        lauf_json_text("offen").as_bytes(),
        0o644,
    );
    let lage = lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna"));
    assert!(lage.harness.is_empty(), "{:?}", lage.harness);
    assert!(!bewerte(&lage).zeilen.iter().any(|z| z.contains("opencode")));
    fs::remove_dir_all(&w).ok();
}

#[test]
fn programmordner_und_harness_der_lage_werden_geprueft() {
    let gut = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []}
    });
    let mit = |feld: &str, wert: serde_json::Value| {
        let mut l = gut.clone();
        l[feld] = wert;
        Lage::aus_json(&l)
    };
    for (feld, wert) in [
        ("programmordner", serde_json::json!("verboten")),
        ("programmordner", serde_json::json!("ok")),
        ("harness", serde_json::json!({"pi": "nicht_gefunden"})),
        (
            "harness",
            serde_json::json!({"copilot": "ausserhalb", "pi": "nicht_eingetragen"}),
        ),
        (
            "harness",
            serde_json::json!({"opencode": "nicht_eingetragen", "pi": "ausserhalb"}),
        ),
    ] {
        assert!(mit(feld, wert.clone()).is_ok(), "{feld} {wert}");
    }
    for (feld, wert) in [
        ("programmordner", serde_json::json!("gelb")),
        ("programmordner", serde_json::json!(true)),
        ("harness", serde_json::json!({"pi": "gelb"})),
        ("harness", serde_json::json!({"opencode": "gelb"})),
        ("harness", serde_json::json!({"pi": 1})),
        ("harness", serde_json::json!({"andere": "nicht_gefunden"})),
        ("harness", serde_json::json!(["pi"])),
    ] {
        assert!(mit(feld, wert.clone()).is_err(), "{feld} {wert}");
    }
}

/// `lauf.json` of `lauf_json_mit` padded with blanks to exactly `laenge` bytes (still valid JSON).
fn lauf_json_auf_laenge(harness: &str, ordner: &str, laenge: usize) -> Vec<u8> {
    let text = lauf_json_mit(harness, ordner);
    let kern = text.trim_end();
    assert!(kern.len() <= laenge);
    format!("{kern}{}", " ".repeat(laenge - kern.len())).into_bytes()
}

#[test]
fn eine_lauf_json_genau_an_der_grenze_wird_gelesen_und_eine_darueber_nicht() {
    use werkbank_pruefen::sammeln::LAUF_GRENZE;
    let ordner = r#"["/srv/beispiel/h/.local"]"#;
    let alle = r#"{"copilot":"/opt/c","pi":"/opt/p"}"#;
    for (name, laenge, ca, po) in [
        ("genau", LAUF_GRENZE, "offen", "verboten"),
        ("darueber", LAUF_GRENZE + 1, "unbekannt", "ok"),
    ] {
        let inhalt = lauf_json_auf_laenge(alle, ordner, laenge);
        let (w, lage) = ca_lage(&format!("grenze-{name}"), |w| {
            schreiben(w, "etc/werkbank/lauf.json", &inhalt, 0o644);
        });
        assert_eq!(lage.ca_zulassung, ca, "{name}");
        assert_eq!(lage.programmordner, po, "{name}");
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn ein_heim_das_keine_ordnerform_hat_schaltet_die_pruefung_der_programmordner_ab() {
    let alle = r#"{"copilot":"/opt/c","pi":"/opt/p"}"#;
    // Jeder Fall nennt einen Programmordner, der unter dem eigenen Heim den Anmeldespeicher decken wuerde.
    for (name, heim, ordner, soll) in [
        (
            "gut",
            "/srv/beispiel/h",
            "/srv/beispiel/h/.local",
            "verboten",
        ),
        ("relativ", "h", "h/.local", "ok"),
        (
            "steuerzeichen",
            "/srv/beispiel/h\\u0001",
            "/srv/beispiel/h\\u0001/.local",
            "ok",
        ),
    ] {
        let text = lauf_json_mit(alle, &format!("[\"{ordner}\"]")).replace(
            "\"heim\":\"/srv/beispiel/h\"",
            &format!("\"heim\":\"{heim}\""),
        );
        let (w, lage) = ca_lage(&format!("heim-{name}"), |w| {
            schreiben(w, "etc/werkbank/lauf.json", text.as_bytes(), 0o644);
        });
        assert_eq!(lage.programmordner, soll, "{name}");
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn die_suche_nach_dem_harness_sieht_nur_ausfuehrbare_dateien_und_erlaubte_wurzeln() {
    let text = lauf_json_mit(r#"{"copilot":"/opt/c","opencode":"/opt/o"}"#, "[]");
    let (w, _) = ca_lage("harness-wurzeln", |w| {
        schreiben(w, "etc/werkbank/lauf.json", text.as_bytes(), 0o644);
    });
    let zustand = |w: &Path| {
        lage_mit(w, &attrappe_ok(eigene_uid()), Some("anna"))
            .harness
            .into_iter()
            .map(|(_, z)| z)
            .collect::<Vec<_>>()
    };
    // eine Datei ohne Ausfuehrrecht zaehlt nicht: nicht gefunden
    schreiben(&w, "srv/beispiel/h/.local/bin/pi", b"x", 0o644);
    assert_eq!(zustand(&w), ["nicht_gefunden"]);
    fs::remove_file(w.join("srv/beispiel/h/.local/bin/pi")).expect("rm");
    // jeder erlaubte Ort fuer den echten Pfad: nicht eingetragen (die Datei kennt das Programm nicht)
    for echt in [
        "opt/pi/pi",
        "usr/lib/pi/pi",
        "srv/beispiel/h/.volta/pi",
        "srv/beispiel/h/.npm-global/pi",
        "srv/beispiel/h/.nvm/pi",
    ] {
        schreiben(&w, echt, b"#!/bin/sh\n", 0o755);
        fs::create_dir_all(w.join("srv/beispiel/h/.local/bin")).expect("bin");
        symlink(w.join(echt), w.join("srv/beispiel/h/.local/bin/pi")).expect("link");
        assert_eq!(zustand(&w), ["nicht_eingetragen"], "{echt}");
        fs::remove_file(w.join("srv/beispiel/h/.local/bin/pi")).expect("rm");
    }
    // ein echter Pfad im Arbeitsordner und ein Ort ohne Programm
    schreiben(&w, "srv/beispiel/h/projekt/pi", b"#!/bin/sh\n", 0o755);
    symlink(
        w.join("srv/beispiel/h/projekt/pi"),
        w.join("srv/beispiel/h/.local/bin/pi"),
    )
    .expect("link");
    assert_eq!(zustand(&w), ["ausserhalb"]);
    fs::remove_file(w.join("srv/beispiel/h/.local/bin/pi")).expect("rm");
    assert_eq!(zustand(&w), ["nicht_gefunden"]);
    fs::remove_dir_all(&w).ok();
}

/// An empty list of refused folders (typed, so that `assert_eq!` needs no guess).
fn no_pairs() -> Vec<(String, String)> {
    Vec::new()
}

const ABGELEHNT_DATEI: &str = "var/lib/werkbank/programmordner-abgelehnt";
const ABHILFE: &str =
    "Abhilfe: Harness unter einem anderen Praefix installieren, dann dpkg-reconfigure werkbank.";

#[test]
fn die_zustandsdatei_der_abgelehnten_programmordner_gibt_einen_befund_je_harness() {
    // Gegenprobe: ohne die Datei gibt es weder einen Eintrag noch eine Zeile.
    let (w, lage) = ca_lage("abgelehnt-ohne", |_| {});
    assert_eq!(lage.abgelehnt, no_pairs());
    let r = bewerte(&lage);
    assert!(
        !r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.programmordner_verboten")),
        "{:?}",
        r.zeilen
    );
    fs::remove_dir_all(&w).ok();
    // Mit der Datei: ein Befund je Harness in der Reihenfolge copilot, pi, opencode; jede andere Zeile der Datei zaehlt nicht.
    for (name, inhalt, soll) in [
        (
            "pi",
            "pi /srv/beispiel/h/.local\n",
            vec![("pi", "/srv/beispiel/h/.local")],
        ),
        (
            "beide-umgekehrt",
            "pi /opt/p\ncopilot /opt/c\n",
            vec![("copilot", "/opt/c"), ("pi", "/opt/p")],
        ),
        (
            "doppelt-die-erste-gilt",
            "pi /opt/a\npi /opt/b\n",
            vec![("pi", "/opt/a")],
        ),
        (
            "opencode",
            "opencode /srv/beispiel/h/.local\n",
            vec![("opencode", "/srv/beispiel/h/.local")],
        ),
        (
            "alle-drei-umgekehrt",
            "opencode /opt/o\npi /opt/p\ncopilot /opt/c\n",
            vec![
                ("copilot", "/opt/c"),
                ("pi", "/opt/p"),
                ("opencode", "/opt/o"),
            ],
        ),
        ("fremdes-harness", "andere /opt/x\n", vec![]),
        ("relativ", "pi relativ\n", vec![]),
        ("blank-im-ordner", "pi /opt/a b\n", vec![]),
        ("ohne-ordner", "pi\n", vec![]),
        ("steuerzeichen", "pi /opt/a\u{7}\n", vec![]),
        ("leer", "", vec![]),
        (
            "gueltige-nach-ungueltiger",
            "x y\npi /opt/p\n",
            vec![("pi", "/opt/p")],
        ),
    ] {
        let (w, lage) = ca_lage(&format!("abgelehnt-{name}"), |w| {
            schreiben(w, ABGELEHNT_DATEI, inhalt.as_bytes(), 0o644);
        });
        let ist: Vec<(&str, &str)> = lage
            .abgelehnt
            .iter()
            .map(|(h, o)| (h.as_str(), o.as_str()))
            .collect();
        assert_eq!(ist, soll, "{name}");
        let r = bewerte(&lage);
        let zeilen: Vec<&String> = r
            .zeilen
            .iter()
            .filter(|z| z.starts_with("pruef.programmordner_verboten: Harness "))
            .collect();
        assert_eq!(zeilen.len(), soll.len(), "{name}");
        for (z, (h, o)) in zeilen.iter().zip(&soll) {
            assert_eq!(
                z.as_str(),
                format!(
                    "pruef.programmordner_verboten: Harness {h} nicht eingetragen. {ABHILFE} Ordner: {o}"
                ),
                "{name}"
            );
        }
        assert_eq!(r.rc, u8::from(!soll.is_empty()), "{name}");
        fs::remove_dir_all(&w).ok();
    }
}

#[test]
fn eine_zustandsdatei_die_kein_gewoehnliches_file_ist_oder_zu_gross_ist_gibt_nichts() {
    use werkbank_pruefen::sammeln::ABGELEHNT_GRENZE;
    // genau an der Grenze wird gelesen (Auffuellung mit Leerzeilen), eine Zeile darueber nicht
    let zeile = "pi /opt/p\n";
    for (name, laenge, soll) in [
        ("genau", ABGELEHNT_GRENZE, 1),
        ("darueber", ABGELEHNT_GRENZE + 1, 0),
    ] {
        let inhalt = format!("{zeile}{}", "\n".repeat(laenge - zeile.len()));
        let (w, lage) = ca_lage(&format!("abgelehnt-grenze-{name}"), |w| {
            schreiben(w, ABGELEHNT_DATEI, inhalt.as_bytes(), 0o644);
        });
        assert_eq!(lage.abgelehnt.len(), soll, "{name}");
        fs::remove_dir_all(&w).ok();
    }
    // ein Verweis wird nicht gefolgt
    let (w, lage) = ca_lage("abgelehnt-verweis", |w| {
        schreiben(w, "var/lib/werkbank/echt", b"pi /opt/p\n", 0o644);
        symlink(w.join("var/lib/werkbank/echt"), w.join(ABGELEHNT_DATEI)).expect("symlink");
    });
    assert_eq!(lage.abgelehnt, no_pairs());
    fs::remove_dir_all(&w).ok();
    // ein Ordner an der Stelle der Datei
    let (w, lage) = ca_lage("abgelehnt-ordner", |w| {
        fs::create_dir_all(w.join(ABGELEHNT_DATEI)).expect("dir");
    });
    assert_eq!(lage.abgelehnt, no_pairs());
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_langer_ordner_wird_am_ende_gekuerzt_und_die_abhilfe_bleibt_ganz() {
    let ordner = format!("/srv/beispiel/{}", "a".repeat(150));
    let (w, lage) = ca_lage("abgelehnt-lang", |w| {
        schreiben(
            w,
            ABGELEHNT_DATEI,
            format!("copilot {ordner}\n").as_bytes(),
            0o644,
        );
    });
    let r = bewerte(&lage);
    let z = r
        .zeilen
        .iter()
        .find(|z| z.starts_with("pruef.programmordner_verboten: Harness copilot"))
        .expect("line");
    assert_eq!(z.len(), 200);
    assert!(z.contains(ABHILFE), "{z}");
    assert!(z.contains(" Ordner: /srv/beispiel/aaa"), "{z}");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_abgelehntes_harness_hat_keinen_zweiten_hinweis_das_andere_behaelt_seinen() {
    // Weder copilot noch pi liegen im Baum: beide haetten den Hinweis "nicht gefunden". pi ist abgelehnt: sein Hinweis entfaellt.
    let text = lauf_json_mit("{}", "[]");
    let (w, lage) = ca_lage("abgelehnt-hinweis", |w| {
        schreiben(w, "etc/werkbank/lauf.json", text.as_bytes(), 0o644);
        schreiben(w, ABGELEHNT_DATEI, b"pi /opt/p\n", 0o644);
    });
    let r = bewerte(&lage);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.hinweis_harness_nicht_gefunden: copilot")),
        "{:?}",
        r.zeilen
    );
    assert!(
        !r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.hinweis_harness_nicht_gefunden: pi")),
        "{:?}",
        r.zeilen
    );
    // Gegenprobe ohne Datei: pi hat seinen Hinweis
    fs::remove_file(w.join(ABGELEHNT_DATEI)).expect("rm");
    let r = bewerte(&lage_mit(&w, &attrappe_ok(eigene_uid()), Some("anna")));
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.hinweis_harness_nicht_gefunden: pi")),
        "{:?}",
        r.zeilen
    );
    fs::remove_dir_all(&w).ok();
}

#[test]
fn die_lage_nimmt_abgelehnte_programmordner_nur_in_der_vertragsform() {
    let gut = serde_json::json!({
        "plattform": "linux", "konten": 1, "dienste": [], "apparmor": "ok", "einstellungen": {"zustand": "ok"},
        "nutzerordner": "ok", "schluessel": "ok", "copilot": "ok", "vault": "ok", "stelle": "ok",
        "paketstand": {"manifest": "ok", "bau": "auslieferung", "version": "gleich", "dateien": []}
    });
    let mit = |wert: serde_json::Value| {
        let mut l = gut.clone();
        l["programmordner_abgelehnt"] = wert;
        Lage::aus_json(&l)
    };
    let eintrag = |h: &str, o: &str| serde_json::json!({"harness": h, "ordner": o});
    // in der Reihenfolge der Ausgabe, auch wenn die Lage sie umgekehrt nennt
    let lage = mit(serde_json::json!([
        eintrag("pi", "/opt/p"),
        eintrag("copilot", "/opt/c")
    ]))
    .expect("ok");
    assert_eq!(
        lage.abgelehnt,
        vec![
            ("copilot".to_owned(), "/opt/c".to_owned()),
            ("pi".to_owned(), "/opt/p".to_owned())
        ]
    );
    assert_eq!(
        mit(serde_json::json!([])).expect("ok").abgelehnt,
        no_pairs()
    );
    for (name, schlecht) in [
        ("kein-array", serde_json::json!("pi")),
        (
            "fremdes-harness",
            serde_json::json!([eintrag("andere", "/opt/p")]),
        ),
        ("relativ", serde_json::json!([eintrag("pi", "opt/p")])),
        ("blank", serde_json::json!([eintrag("pi", "/opt/a b")])),
        (
            "doppelt",
            serde_json::json!([eintrag("pi", "/opt/a"), eintrag("pi", "/opt/b")]),
        ),
        (
            "zusatzfeld",
            serde_json::json!([{"harness": "pi", "ordner": "/opt/p", "x": 1}]),
        ),
        ("kein-objekt", serde_json::json!(["pi"])),
        (
            "zu-lang",
            serde_json::json!([eintrag("pi", &format!("/{}", "a".repeat(1024)))]),
        ),
    ] {
        assert!(mit(schlecht).is_err(), "{name}");
    }
}

#[test]
fn eine_datei_gleicher_groesse_mit_anderem_inhalt_weicht_ab() {
    let w = eigener_ordner("gleiche-groesse");
    baum(&w, "1.2.3", false);
    let pfad = "usr/bin/werkbank-pruefen";
    let mut inhalt = format!("inhalt von {pfad}").into_bytes();
    inhalt[0] = b'X';
    schreiben(&w, pfad, &inhalt, 0o755);
    let sys = Attrappe {
        antworten: vec![("dpkg-query", "werkbank", Some((0, "1.2.3".to_owned())))],
        aufrufe: RefCell::new(Vec::new()),
    };
    let p = lage_mit(&w, &sys, None).paketstand;
    assert_eq!(p.dateien, vec![(pfad.to_owned(), Abweichung::Abweichend)]);
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_verweis_auf_ein_gueltiges_manifest_oder_gueltige_einstellungen_zaehlt_nicht() {
    let w = eigener_ordner("verweise");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    let sys = attrappe_ok(eigene_uid());
    let vorher = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        (
            vorher.paketstand.manifest.as_str(),
            vorher.einstellungen.zustand.as_str()
        ),
        ("ok", "ok"),
        "counter-check: the real files are valid"
    );
    for rel in [
        "usr/share/werkbank/manifest.json",
        "var/lib/werkbank/anna/einstellungen.json",
    ] {
        let echt = w.join(rel);
        let ziel = w.join(format!("{rel}.echt"));
        fs::rename(&echt, &ziel).expect("move");
        symlink(&ziel, &echt).expect("link");
    }
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(lage.paketstand.manifest, "ungueltig");
    assert_eq!(lage.einstellungen.zustand, "fehlt");
    fs::remove_dir_all(&w).ok();
}

/// The ids of the user count only from a successful `id` with digits; otherwise the probe runs as `nobody`.
#[test]
fn die_ids_des_nutzers_gelten_nur_aus_einem_erfolgreichen_id_mit_ziffern() {
    let w = eigener_ordner("ids");
    apparmor_baum(&w, false, true, EIGENE_A);
    schreiben(&w, STARTER, b"starter", 0o755);
    let reuid = |u: Option<(i32, String)>| {
        let s = Attrappe {
            antworten: vec![
                ("id", "-u", u),
                ("id", "-g", Some((0, "1000\n".to_owned()))),
                ("setpriv", "/usr/bin/bwrap", Some((1, String::new()))),
            ],
            aufrufe: RefCell::new(Vec::new()),
        };
        let _ = lage_mit(&w, &s, Some("anna"));
        let aufrufe = s.aufrufe.borrow();
        let probe = aufrufe
            .iter()
            .find(|z| z.starts_with("setpriv ") && z.contains("/usr/bin/bwrap"))
            .expect("the probe of the system bwrap ran")
            .clone();
        probe
            .split_whitespace()
            .skip_while(|t| *t != "--reuid")
            .nth(1)
            .expect("--reuid")
            .to_owned()
    };
    assert_eq!(reuid(Some((0, "4321\n".to_owned()))), "4321");
    assert_eq!(reuid(Some((1, "4321\n".to_owned()))), "65534");
    assert_eq!(reuid(Some((0, "\n".to_owned()))), "65534");
    assert_eq!(reuid(Some((0, "43a1\n".to_owned()))), "65534");
    fs::remove_dir_all(&w).ok();
}

/// The names of the own profile: `profile <name> ... {` and `/path ... {`; a nested block (a hat) is no profile.
#[test]
fn die_profilnamen_kommen_aus_profile_und_pfadzeilen() {
    let w = eigener_ordner("profilnamen");
    let scheitert = ("setpriv", "/usr/bin/bwrap", Some((1, String::new())));
    let probe_ok = (
        "setpriv",
        "/usr/lib/werkbank/bwrap",
        Some((0, String::new())),
    );
    for (text, geladen) in [
        (
            "/usr/lib/werkbank/bwrap {\n  userns,\n}\n",
            "/usr/lib/werkbank/bwrap (enforce)\n",
        ),
        (
            "profile werkbank-bwrap /usr/lib/werkbank/bwrap {\n  userns,\n  ^kind {\n  }\n}\n",
            "werkbank-bwrap (enforce)\n",
        ),
    ] {
        apparmor_baum(&w, true, true, geladen);
        schreiben(&w, PROFIL_B, text.as_bytes(), 0o644);
        schreiben(&w, "usr/lib/werkbank/bwrap", b"bwrap", 0o755);
        assert_eq!(
            apparmor(&w, vec![scheitert.clone(), probe_ok.clone()]),
            "ok",
            "{text}"
        );
    }
    fs::remove_dir_all(&w).ok();
}

/// Accounts: lines of `etc/passwd` with seven fields, a uid from 1000 to 59999 and a shell that is not `nologin` or `false`.
#[test]
fn die_konten_sind_die_anmeldbaren_nutzer_aus_passwd() {
    let w = eigener_ordner("konten");
    let sys = attrappe_ok(eigene_uid());
    assert_eq!(
        lage_mit(&w, &sys, None).konten,
        1,
        "no passwd counts as one"
    );
    schreiben(
        &w,
        "etc/passwd",
        concat!(
            "root:x:0:0:root:/root:/bin/bash\n",
            "anna:x:1000:1000::/srv/beispiel/anna:/bin/bash\n",
            "bert:x:59999:1000::/srv/beispiel/bert:/bin/sh\n",
            "nobody:x:65534:65534::/nonexistent:/usr/sbin/nologin\n",
            "dienst:x:999:999::/var/lib/dienst:/bin/bash\n",
            "hoch:x:60000:1000::/srv/beispiel/hoch:/bin/bash\n",
            "gesperrt:x:1001:1000::/srv/beispiel/gesperrt:/usr/sbin/nologin\n",
            "falsch:x:1002:1000::/srv/beispiel/falsch:/bin/false\n",
            "kurz:x:1003:1000::/srv/beispiel/kurz\n",
            "zahl:x:abc:1000::/srv/beispiel/zahl:/bin/bash\n",
        )
        .as_bytes(),
        0o644,
    );
    assert_eq!(lage_mit(&w, &sys, None).konten, 2);
    schreiben(
        &w,
        "etc/passwd",
        b"root:x:0:0:root:/root:/bin/bash\n",
        0o644,
    );
    assert_eq!(lage_mit(&w, &sys, None).konten, 1, "at least one");
    fs::remove_dir_all(&w).ok();
}

#[test]
fn ein_anhang_ohne_stern_vorn_beginnt_am_anfang_des_pfads() {
    assert!(!anhang_trifft("/usr/bin/bw*", "/x/usr/bin/bwrap"));
    assert!(anhang_trifft("/usr/*/bwrap", "/usr/bin/bwrap"));
    assert!(anhang_trifft("/usr/*/*rap", "/usr/bin/bwrap"));
}

/// Addendum "Rolle aus der Gruppe": the rules of the role group, each with its counter-check.
#[test]
fn die_rollengruppe_hat_kein_mitglied_kein_passwort_und_ist_keine_hauptgruppe() {
    let g = "root:x:0:\nwb-bruecke:x:991:\n";
    let p = "root:x:0:0:root:/root:/bin/bash\nanna:x:1000:1000::/srv/beispiel/anna:/bin/bash\n";
    assert_eq!(rollengruppe_zustand(g, p, None), ("ok", Some(991)));
    for pw in ["!", "*", ""] {
        let g = g.replace("wb-bruecke:x:", &format!("wb-bruecke:{pw}:"));
        assert_eq!(rollengruppe_zustand(&g, p, None).0, "ok", "{pw}");
    }
    assert_eq!(
        rollengruppe_zustand("root:x:0:\n", p, None),
        ("fehlt", None)
    );
    assert_eq!(
        rollengruppe_zustand("wb-bruecke:x\n", p, None),
        ("fehlt", None),
        "a line of another form is no entry"
    );
    for (group, passwd, grund) in [
        (format!("{g}wb-bruecke:x:992:\n"), p.to_owned(), "twice"),
        (g.replace(":991:", ":0:"), p.to_owned(), "gid 0"),
        (g.replace(":991:", ":9x1:"), p.to_owned(), "gid no number"),
        (
            g.replace(":991:", ":+991:"),
            p.to_owned(),
            "gid with a sign",
        ),
        (g.replace(":991:", "::"), p.to_owned(), "gid empty"),
        (g.replace(":991:", ":991:anna"), p.to_owned(), "member"),
        (
            g.replace("wb-bruecke:x:", "wb-bruecke:$6$a$b:"),
            p.to_owned(),
            "password",
        ),
        (
            g.to_owned(),
            p.replace("1000:1000:", "1000:991:"),
            "primary group of the person",
        ),
        (
            g.to_owned(),
            format!("{p}dienst:x:1002:991::/srv/beispiel/d:/usr/sbin/nologin\n"),
            "primary group of any account",
        ),
    ] {
        assert_eq!(
            rollengruppe_zustand(&group, &passwd, None).0,
            "mitglied",
            "{grund}"
        );
    }
    // /etc/gshadow: locked or empty password and no one named is fine; a password, an administrator or a member is not
    for s in [
        "wb-bruecke:!::\n",
        "wb-bruecke:!*::\n",
        "wb-bruecke:*::\n",
        "wb-bruecke:::\n",
        "anders:$6$x::anna\n",
    ] {
        assert_eq!(rollengruppe_zustand(g, p, Some(s)).0, "ok", "{s}");
    }
    for s in [
        "wb-bruecke:$6$a$b::\n",
        "wb-bruecke:!:anna:\n",
        "wb-bruecke:!::anna\n",
    ] {
        assert_eq!(rollengruppe_zustand(g, p, Some(s)).0, "mitglied", "{s}");
    }
}

/// Addendum "Rolle aus der Gruppe": the role program is an ordinary file of root with the group of the role group and
/// exactly 2755; every other look is `modus`, nothing is `fehlt`, a failed look `nicht_pruefbar`.
#[test]
fn das_rollenprogramm_ist_genau_root_wb_bruecke_2755() {
    let k = |uid, gid, modus, datei| {
        Ok(Some(Kennwerte {
            uid,
            gid,
            modus,
            datei,
        }))
    };
    assert_eq!(
        rollenprogramm_zustand(&k(0, 991, 0o2755, true), Some(991)),
        "ok"
    );
    for (blick, gid, grund) in [
        (k(0, 991, 0o755, true), Some(991), "without setgid"),
        (k(0, 991, 0o6755, true), Some(991), "with setuid"),
        (k(0, 991, 0o2775, true), Some(991), "writable for the group"),
        (
            k(0, 991, 0o2750, true),
            Some(991),
            "not executable for others",
        ),
        (k(1000, 991, 0o2755, true), Some(991), "not root"),
        (k(0, 0, 0o2755, true), Some(991), "group root"),
        (k(0, 991, 0o2755, false), Some(991), "a link or no file"),
        (k(0, 991, 0o2755, true), None, "the group is missing"),
    ] {
        assert_eq!(rollenprogramm_zustand(&blick, gid), "modus", "{grund}");
    }
    assert_eq!(rollenprogramm_zustand(&Ok(None), Some(991)), "fehlt");
    assert_eq!(
        rollenprogramm_zustand(&Err(std::io::Error::other("x")), Some(991)),
        "nicht_pruefbar"
    );
}

/// The collection reads the role group from the tree and the program through the look of the system: the healthy tree is
/// green; a member, a missing group, a real program file of the test user (no setgid) and an unreadable `/etc/gshadow`
/// give their lines after the lines of the units.
#[test]
fn rollengruppe_und_rollenprogramm_im_baum() {
    let w = eigener_ordner("rolle");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let sys = attrappe_ok(eigene_uid());
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        (lage.rollengruppe.as_str(), lage.rollenprogramm.as_str()),
        ("ok", "ok")
    );
    // a member: the group line and still the program checked against its gid
    schreiben(
        &w,
        "etc/group",
        b"root:x:0:\nwb-bruecke:x:991:anna\n",
        0o644,
    );
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        (lage.rollengruppe.as_str(), lage.rollenprogramm.as_str()),
        ("mitglied", "ok")
    );
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert!(
        r.zeilen[0].starts_with("pruef.rollengruppe_mitglied: "),
        "{:?}",
        r.zeilen
    );
    // the group is missing: the program cannot have its group either
    schreiben(&w, "etc/group", b"root:x:0:\n", 0o644);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        (lage.rollengruppe.as_str(), lage.rollenprogramm.as_str()),
        ("fehlt", "modus")
    );
    // the real file of the made-up tree: owned by the test user, 0644
    schreiben(&w, "etc/group", b"root:x:0:\nwb-bruecke:x:991:\n", 0o644);
    let echt = Attrappe {
        antworten: attrappe_ok(eigene_uid())
            .antworten
            .into_iter()
            .filter(|(p, _, _)| *p != "kennwerte")
            .collect(),
        aufrufe: RefCell::new(Vec::new()),
    };
    assert_eq!(lage_mit(&w, &echt, Some("anna")).rollenprogramm, "modus");
    fs::remove_file(w.join("usr/lib/werkbank/werkbank-modellweg")).expect("rm");
    assert_eq!(lage_mit(&w, &echt, Some("anna")).rollenprogramm, "fehlt");
    // a failed look
    let kaputt = Attrappe {
        antworten: vec![("kennwerte", "usr/lib/werkbank/werkbank-modellweg", None)],
        aufrufe: RefCell::new(Vec::new()),
    };
    assert_eq!(
        lage_mit(&w, &kaputt, Some("anna")).rollenprogramm,
        "nicht_pruefbar"
    );
    // /etc/gshadow with a password; then not readable (only when this process cannot read a file of mode 0)
    schreiben(&w, "etc/gshadow", b"wb-bruecke:$6$a$b::\n", 0o640);
    assert_eq!(lage_mit(&w, &sys, Some("anna")).rollengruppe, "mitglied");
    schreiben(&w, "etc/gshadow", b"wb-bruecke:!::\n", 0o000);
    if fs::read(w.join("etc/gshadow")).is_err() {
        let lage = lage_mit(&w, &sys, Some("anna"));
        assert_eq!(
            (lage.rollengruppe.as_str(), lage.rollenprogramm.as_str()),
            ("nicht_pruefbar", "ok")
        );
    }
    fs::set_permissions(w.join("etc/gshadow"), fs::Permissions::from_mode(0o600)).expect("mode");
    assert_eq!(lage_mit(&w, &sys, Some("anna")).rollengruppe, "ok");
    // no file of the groups at all
    fs::remove_file(w.join("etc/group")).expect("rm");
    assert_eq!(
        lage_mit(&w, &sys, Some("anna")).rollengruppe,
        "nicht_pruefbar"
    );
    fs::remove_dir_all(&w).ok();
}

/// The real look of the system: the mode bits without the kind of the file, `Ok(None)` for nothing there and an error for a
/// look that fails (a path below an ordinary file).
#[test]
fn der_echte_blick_auf_eine_datei() {
    let w = eigener_ordner("blick");
    schreiben(&w, "f", b"x", 0o640);
    let k = Echt.kennwerte(&w.join("f")).expect("look").expect("there");
    assert_eq!((k.modus, k.datei, k.uid), (0o640, true, eigene_uid()));
    assert!(!Echt.kennwerte(&w).expect("look").expect("there").datei);
    assert!(Echt.kennwerte(&w.join("fehlt")).expect("look").is_none());
    assert!(Echt.kennwerte(&w.join("f/unter")).is_err(), "below a file");
    fs::remove_dir_all(&w).ok();
}

/// The chain of the holder (decision of the orchestrator, 28.11.2026): a line `halter.kette_fehler` or a start ended with
/// `halter.kette_rechte` in the journal of the latest run of `wb-halter.service` turns the result red with its sentence; a journal
/// without them stays green; a failed read is `nicht_pruefbar`. The read names the unit, the uid of the user and the id of the run.
#[test]
fn die_kette_des_halters_aus_dem_journal() {
    assert_eq!(halter_kette_aus(""), "ok");
    assert_eq!(
        halter_kette_aus("halter.antwortform: {}\nhalter.pfad_verboten: x\n"),
        "ok"
    );
    let fehler =
        "halter.kette_fehler: {\"art\":\"halter.pfad_verboten\",\"klasse\":\"ein_ausgabe\"}";
    assert_eq!(halter_kette_aus(&format!("a\n{fehler}\nb")), "fehler");
    assert_eq!(
        halter_kette_aus(&format!(
            "{fehler}\nhalter.kette_rechte: Kette nicht schreibbar\n"
        )),
        "rechte"
    );
    // only at the start of a message: a name that holds the word is no finding
    assert_eq!(halter_kette_aus("x halter.kette_fehler: y"), "ok");
    let w = eigener_ordner("halter-kette");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let uid = eigene_uid();
    let mit_journal = |antwort: Option<(i32, String)>| {
        let mut sys = attrappe_ok(uid);
        sys.antworten.retain(|(p, _, _)| *p != "journalctl");
        sys.antworten
            .insert(0, ("journalctl", "wb-halter", antwort));
        let lage = lage_mit(&w, &sys, Some("anna"));
        let aufruf = sys
            .aufrufe
            .borrow()
            .iter()
            .find(|a| a.starts_with("journalctl"))
            .cloned()
            .expect("journalctl was called");
        (lage, aufruf)
    };
    let (lage, aufruf) = mit_journal(Some((0, format!("{fehler}\n"))));
    assert_eq!(lage.halter_kette, "fehler");
    assert_eq!(
        aufruf,
        format!(
            "journalctl --no-pager -q -o cat -n 20000 _SYSTEMD_USER_UNIT=wb-halter.service _UID={uid} _SYSTEMD_INVOCATION_ID=0123456789abcdef0123456789abcdef"
        )
    );
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.halter_kette_fehler: ")),
        "{:?}",
        r.zeilen
    );
    let (lage, _) = mit_journal(Some((
        0,
        "halter.kette_rechte: Kette nicht schreibbar\n".to_owned(),
    )));
    assert_eq!(lage.halter_kette, "rechte");
    let r = bewerte(&lage);
    assert_eq!(r.rc, 1);
    assert!(
        r.zeilen
            .iter()
            .any(|z| z.starts_with("pruef.halter_kette_rechte: "))
    );
    let (lage, _) = mit_journal(Some((0, "halter.antwortform: {}\n".to_owned())));
    assert_eq!(lage.halter_kette, "ok");
    assert_eq!(bewerte(&lage).rc, 0);
    for antwort in [None, Some((1, String::new()))] {
        let (lage, _) = mit_journal(antwort);
        assert_eq!(lage.halter_kette, "nicht_pruefbar");
        assert!(
            bewerte(&lage)
                .zeilen
                .iter()
                .any(|z| z.starts_with("pruef.halter_kette_nicht_pruefbar: "))
        );
    }
    fs::remove_dir_all(&w).ok();
}

fn faelle_ordner() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/paket")
}

fn fall_lesen(pfad: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(pfad).expect("case file")).expect("case JSON")
}

fn leck(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The answers of the stand-in for one case `sammeln-*` of the part `neustart`: per unit `systemctl show` and the link
/// `proc/<pid>/exe` in the made-up tree as the case says.
fn neustart_antworten(w: &Path, fall: &serde_json::Value) -> Vec<Antwort> {
    use std::os::unix::fs::MetadataExt;
    let mut vorne = Vec::new();
    for (i, e) in fall["einheiten"]
        .as_array()
        .expect("units")
        .iter()
        .enumerate()
    {
        let einheit = e["name"].as_str().expect("name");
        let pid = 4100 + i;
        let datei = w.join(PROGRAMME[i]);
        let ctime = fs::metadata(&datei).expect("program").ctime();
        let start = match e["start"].as_str().expect("start") {
            "vor" => format!("@{}", ctime - 5),
            "gleich" => format!("@{ctime}"),
            "nach" => format!("@{}", ctime + 5),
            _ => String::new(),
        };
        let aktiv = if e["aktiv"] == true {
            "active"
        } else {
            "inactive"
        };
        let antwort = (e["zeigen"] == true).then(|| {
            (
                0,
                format!(
                    "LoadState=loaded\nActiveState={aktiv}\nMainPID={pid}\nExecMainStartTimestamp={start}\nInvocationID=0123456789abcdef0123456789abcdef\n"
                ),
            )
        });
        vorne.push(("systemctl", leck(format!("-- {einheit}")), antwort));
        let exe = w.join(format!("proc/{pid}/exe"));
        fs::create_dir_all(exe.parent().expect("parent")).expect("proc");
        match e["exe"].as_str().expect("exe") {
            "gleich" => symlink(&datei, &exe).expect("link"),
            "geloescht" => symlink(format!("{} (deleted)", datei.display()), &exe).expect("link"),
            "andere" => symlink(w.join("srv/andere-datei"), &exe).expect("link"),
            _ => {}
        }
        if e["datei"] == false {
            fs::remove_file(&datei).expect("remove program");
        }
    }
    vorne
}

/// The answers of the stand-in for one case `sammeln-*` of the part `kette`: `systemctl show` of the holder with the id of the
/// case and `journalctl` per id of a run.
fn kette_antworten(fall: &serde_json::Value) -> Vec<Antwort> {
    let id = match &fall["invocation"] {
        serde_json::Value::String(s) => format!("InvocationID={s}\n"),
        _ => String::new(),
    };
    let mut vorne: Vec<Antwort> = vec![(
        "systemctl",
        "-- wb-halter.service",
        Some((
            0,
            format!("LoadState=loaded\nActiveState=active\nMainPID=0\n{id}"),
        )),
    )];
    let rc = i32::try_from(fall["journal_rc"].as_i64().unwrap_or(0)).expect("rc");
    for (k, text) in fall["journal"].as_object().expect("journal") {
        vorne.push((
            "journalctl",
            leck(format!("_SYSTEMD_INVOCATION_ID={k}")),
            Some((rc, text.as_str().expect("text").to_owned())),
        ));
    }
    vorne.push(("journalctl", "wb-halter", Some((rc, String::new()))));
    vorne
}

/// The state of one case `sammeln-*` (decision of the orchestrator, 28.11.2026) through the real collector.
fn sammeln_fall(name: &str, fall: &serde_json::Value) -> String {
    let w = eigener_ordner(&format!("sammeln-{name}"));
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    schreiben(&w, "srv/andere-datei", b"andere", 0o755);
    let mut sys = attrappe_ok(eigene_uid());
    let mut vorne = if fall["teil"] == "neustart" {
        neustart_antworten(&w, fall)
    } else {
        kette_antworten(fall)
    };
    vorne.append(&mut sys.antworten);
    sys.antworten = vorne;
    let umgebung = Umgebung {
        wurzel: w.clone(),
        nutzer: Some("anna".to_owned()),
        root: fall["root"].as_bool().unwrap_or(true),
        system: &sys,
    };
    let lage = umgebung.lage();
    fs::remove_dir_all(&w).ok();
    if fall["teil"] == "neustart" {
        lage.neustart
    } else {
        lage.halter_kette
    }
}

/// Every case `sammeln-*` of the contract (decision of the orchestrator, 28.11.2026, form 3 and addendum 1): the collector gives the
/// state the case expects (written by bau-faelle.py).
#[test]
fn jeder_fall_sammeln_des_vertrags() {
    let mut namen: Vec<String> = fs::read_dir(faelle_ordner().join("faelle"))
        .expect("cases")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("sammeln-"))
        .collect();
    namen.sort();
    assert!(namen.len() >= 19, "{}", namen.len());
    let mut falsch = Vec::new();
    for n in &namen {
        let fall = fall_lesen(&faelle_ordner().join("faelle").join(n));
        let erw = fall_lesen(&faelle_ordner().join("erwartet").join(n));
        let z = sammeln_fall(n.trim_end_matches(".json"), &fall);
        if z != erw["zustand"].as_str().expect("state") {
            falsch.push(format!("{n}: {z} != {}", erw["zustand"]));
        }
    }
    assert!(falsch.is_empty(), "{falsch:?}");
}

/// The pieces of the reading: `wert` takes only a whole key, `aufruf_kennung` only 32 lowercase hex digits, and `neustart_aus`
/// puts an old program before a state that cannot be told.
#[test]
fn die_teile_der_abfrage() {
    let z = "LoadState=loaded\nActiveStateX=1\nActiveState=active\nMainPID=7\n";
    assert_eq!(wert(z, "ActiveState"), Some("active"));
    assert_eq!(wert(z, "MainPID"), Some("7"));
    assert_eq!(wert(z, "Main"), None);
    assert_eq!(wert(z, "InvocationID"), None);
    assert_eq!(dienst_aus(None), "nicht_pruefbar");
    assert_eq!(
        dienst_aus(Some("LoadState=error\nActiveState=inactive\n")),
        "inaktiv"
    );
    assert_eq!(
        dienst_aus(Some("LoadState=masked\nActiveState=inactive\n")),
        "inaktiv"
    );
    assert!(aufruf_kennung("0123456789abcdef0123456789abcdef"));
    assert!(aufruf_kennung("9a00000000000000000000000000000f"));
    for falsch in [
        "0123456789abcdef0123456789abcde",
        "0123456789abcdef0123456789abcdef0",
        "0123456789ABCDEF0123456789abcdef",
        "0123456789abcdeg0123456789abcdef",
        "g123456789abcdef0123456789abcdef",
        "`123456789abcdef0123456789abcdef",
        "/123456789abcdef0123456789abcdef",
        ":123456789abcdef0123456789abcdef",
    ] {
        assert!(!aufruf_kennung(falsch), "{falsch}");
    }
    assert_eq!(neustart_aus(&[]), "ok");
    assert_eq!(neustart_aus(&[Ok(None), Ok(Some(false))]), "ok");
    assert_eq!(neustart_aus(&[Err(()), Ok(Some(true))]), "noetig");
    assert_eq!(neustart_aus(&[Ok(Some(false)), Err(())]), "nicht_pruefbar");
}

/// The chain and the restart come from one call of `systemctl show` per unit; the call asks for the five values with unix
/// timestamps, and the journal is read once, without `-b`. A healthy tree with an active unit without a main process stays green.
#[test]
fn eine_abfrage_je_einheit_mit_den_fuenf_werten() {
    let w = eigener_ordner("fuenf-werte");
    baum(&w, "1.2.3", false);
    nutzerdaten(&w, true);
    schreiben(&w, "usr/bin/bwrap", b"bwrap", 0o755);
    let sys = attrappe_ok(eigene_uid());
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        (lage.neustart.as_str(), lage.halter_kette.as_str()),
        ("ok", "ok")
    );
    let aufrufe: Vec<String> = sys
        .aufrufe
        .borrow()
        .iter()
        .filter(|a| a.starts_with("systemctl"))
        .cloned()
        .collect();
    assert_eq!(aufrufe.len(), 3, "{aufrufe:?}");
    assert_eq!(
        aufrufe[2],
        "systemctl --user --machine=anna@ show --no-pager --timestamp=unix -p LoadState -p ActiveState -p MainPID -p ExecMainStartTimestamp -p InvocationID -- wb-halter.service"
    );
    let journal: Vec<String> = sys
        .aufrufe
        .borrow()
        .iter()
        .filter(|a| a.starts_with("journalctl"))
        .cloned()
        .collect();
    assert_eq!(journal.len(), 1, "{journal:?}");
    assert!(!journal[0].contains(" -b "), "{}", journal[0]);
    assert_eq!(bewerte(&lage).rc, 0);
    let mut np = lage.clone();
    np.neustart = "nicht_pruefbar".to_owned();
    assert!(np.nicht_pruefbar());
    fs::remove_dir_all(&w).ok();
}

/// Contract 8, part E, section E7 (E-2): each company path of `/etc/werkbank/vorgabe.json` gives one note with its path or its
/// diagnosis, with the rule of "Lauf starten"; a note, no finding, so the exit code stays 0. Stand-ins only: no service, no key.
#[test]
fn jeder_firmenweg_der_vorgabe_gibt_eine_hinweiszeile() {
    let vorgabe = br#"{"fassung": 2, "klassen": ["oeffentlich", "intern", "kundendaten"], "vorgabestufe": "kundendaten",
 "kunden": [], "kundendaten_an_cloud": {"vorgabe": "nie", "freigaben": []}, "routen": [
 {"schluessel": "copilot", "art": "cloud", "klasse": "intern", "netzziele": [
  {"host": "api.business.githubcopilot.com", "port": 443, "zugriff": "kopf-einsetzen", "schluessel": true,
   "pfade": [{"methode": "POST", "pfad": "/chat/completions"}]}]},
 {"schluessel": "lokal", "art": "lokal", "klasse": "kundendaten",
  "ziel": "https://gateway.firma.example:8443/v1", "modell": "lokal-beispiel/modell-a", "netzziele": []}]}"#;
    let (w, lage) = ca_lage("firmenwege", |w| {
        schreiben(
            w,
            "etc/werkbank/lauf.json",
            lauf_json_text("offen").as_bytes(),
            0o644,
        );
        schreiben(w, "etc/werkbank/vorgabe.json", vorgabe, 0o644);
    });
    // Counter-check (addendum of 18.12.2026): the entry in `schluessel` of `lauf.json` no longer counts; without
    // `anmeldung.gateway` in the store of the holder the gateway has no key.
    assert_eq!(
        lage.firmenwege,
        vec![
            ("copilot".to_owned(), "fw.ca_offen".to_owned()),
            ("lokal".to_owned(), "fw.schluessel_fehlt".to_owned())
        ]
    );
    let gateway = "srv/beispiel/anna/.local/state/agent-workbench/halter/geheim/anmeldung.gateway";
    symlink("/etc/hostname", w.join(gateway)).expect("link");
    let sys = attrappe_ok(eigene_uid());
    assert_eq!(
        lage_mit(&w, &sys, Some("anna")).firmenwege[1].1,
        "fw.schluessel_fehlt",
        "a link is no sign-in"
    );
    fs::remove_file(w.join(gateway)).expect("remove the link");
    schreiben(&w, gateway, b"wert\n", 0o600);
    let lage = lage_mit(&w, &sys, Some("anna"));
    assert_eq!(
        lage.firmenwege,
        vec![
            ("copilot".to_owned(), "fw.ca_offen".to_owned()),
            ("lokal".to_owned(), "firmen-gateway".to_owned())
        ]
    );
    // The only local route has an `https` target: the key file of the model path is not needed, its absence is no finding
    // (paket contract, addendum "Gateway-Schlüssel im Halter"); the test of the key file shows `fehlt` without a default.
    fs::remove_file(w.join("var/lib/werkbank/anna/modellweg.schluessel")).expect("remove");
    assert_eq!(lage_mit(&w, &sys, Some("anna")).schluessel, "ok");
    let r = bewerte(&lage);
    assert_eq!(r.rc, 0);
    assert!(
        r.zeilen
            .contains(&"pruef.hinweis_firmenweg: Route copilot: fw.ca_offen".to_owned())
    );
    assert!(
        r.zeilen
            .contains(&"pruef.hinweis_firmenweg: Route lokal: firmen-gateway".to_owned())
    );
    fs::remove_dir_all(&w).ok();
}
