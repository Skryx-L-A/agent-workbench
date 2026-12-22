//! The program `wb` itself: outside Windows it is not available; under Windows (VM, no account needed) each subcommand ends
//! with its fixed code, and the real machine answers the parts that exist.

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_wb");

/// Outside Windows and Linux the program says that it is not available and ends with 2, for every call.
#[cfg(not(any(windows, target_os = "linux")))]
#[test]
fn ausserhalb_von_windows_nicht_verfuegbar() {
    for a in [&[][..], &["--version"], &["pruefen"]] {
        let aus = Command::new(BIN).args(a).output().expect("program starts");
        assert_eq!(aus.status.code(), Some(2), "{a:?}");
        assert_eq!(aus.stdout, b"");
        assert_eq!(aus.stderr, b"wb: nicht verfuegbar: only on Windows\n");
    }
}

/// Under Linux `wb pruefen` runs `werkbank-pruefen` (the tests in `tests/wb_pruefen.rs`). Every other call that Linux does not serve
/// ends with 2, and its line names the commands of Linux (contract `rust/spec/paket`, section "Das Programm wb unter Linux").
#[cfg(target_os = "linux")]
#[test]
fn unter_linux_nicht_verfuegbar_mit_den_befehlen_von_linux() {
    let zeile: &[u8] = b"wb: nicht verfuegbar: only on Windows (unter Linux: wb pruefen, wb vorgabe, wb protokoll, wb sichern, wb wiederherstellen, wb sicherung)\n";
    for a in [
        &[][..],
        &["--version"],
        &["halter"],
        &["lizenzen"],
        &["stelle", "einrichten"],
    ] {
        let aus = Command::new(BIN).args(a).output().expect("program starts");
        assert_eq!(aus.status.code(), Some(2), "{a:?}");
        assert_eq!(aus.stdout, b"");
        assert_eq!(aus.stderr, zeile, "{a:?}");
    }
}

/// Outside Windows `wb protokoll …` runs (contract paket, part "wb protokoll"): a wrong call ends with 64 before any connection, and
/// a folder of the socket that does not exist ends with 69 and nothing on stdout.
#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_laeuft_protokoll() {
    for a in [
        &["protokoll"][..],
        &["protokoll", "einsicht", "stelle", "2026-11"],
        &[
            "protokoll",
            "einsicht",
            "fremd",
            "2026-11",
            "--ordner",
            "/srv/beispiel/k",
        ],
    ] {
        let aus = Command::new(BIN).args(a).output().expect("program starts");
        assert_eq!(aus.status.code(), Some(64), "{a:?}");
        assert_eq!(aus.stdout, b"");
        assert_eq!(
            aus.stderr,
            b"wb.aufruf: Das Programm kennt diesen Aufruf nicht.\n"
        );
    }
    let fehlt = std::env::temp_dir().join(format!("wb-protokoll-fehlt-{}", std::process::id()));
    let aus = Command::new(BIN)
        .args(["protokoll", "export", "stelle", "2026-11", "--ordner"])
        .arg(&fehlt)
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, b"");
    assert_eq!(
        aus.stderr,
        b"wb.protokoll_stelle_nicht_erreichbar wb.protokoll_ordner_unsicher\n"
    );
}

/// Outside Windows `wb vorgabe …` runs (contract paket, part "wb vorgabe"): a wrong call ends with 64, `pruefen` reads the list of
/// Linux and is red while two readers are missing, whatever the machine holds.
#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_laeuft_vorgabe() {
    for a in [
        &["vorgabe"][..],
        &["vorgabe", "x"],
        &["vorgabe", "pruefen", "konto"],
        &["vorgabe", "setzen", "harness", "pi", "C:\\pi\\pi.exe"],
    ] {
        let aus = Command::new(BIN).args(a).output().expect("program starts");
        assert_eq!(aus.status.code(), Some(64), "{a:?}");
        assert_eq!(aus.stdout, b"");
        assert_eq!(
            aus.stderr,
            b"wb.aufruf: Das Programm kennt diesen Aufruf nicht.\n"
        );
    }
    let aus = Command::new(BIN)
        .args(["vorgabe", "pruefen"])
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(1));
    assert_eq!(aus.stderr, b"");
    let text = String::from_utf8(aus.stdout).expect("utf-8");
    let zeilen: Vec<&str> = text.lines().collect();
    assert_eq!(zeilen.len(), 6, "{text}");
    assert!(
        zeilen.iter().all(|z| z.starts_with("wb.vorgabe_")),
        "{text}"
    );
    assert!(zeilen[5].starts_with("wb.vorgabe_rot: "), "{text}");
    let aus = Command::new(BIN)
        .args(["vorgabe", "zeigen"])
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(1));
    assert!(aus.stdout.is_ascii());
}

#[cfg(windows)]
fn rufe(a: &[&str]) -> (Option<i32>, String, String) {
    let aus = Command::new(BIN).args(a).output().expect("program starts");
    (
        aus.status.code(),
        String::from_utf8(aus.stdout).expect("utf-8"),
        String::from_utf8(aus.stderr).expect("utf-8"),
    )
}

/// The project root of the calls of `wb laufordner anlegen` (decision of the orchestrator, 11.12.2026: the option is required).
#[cfg(windows)]
const WURZEL: &str = "C:\\Projekte\\wb-test";

/// Without `--projektwurzel` the call ends with 64 `wb.projektwurzel_fehlt` before every other step and makes nothing, elevated or
/// not (decision of the orchestrator, 11.12.2026).
#[cfg(windows)]
#[test]
fn laufordner_ohne_projektwurzel_endet_mit_64() {
    let ich = winsys::eigene_sid().expect("own SID");
    let ziel = winsys::programmdaten()
        .expect("ProgramData")
        .join("agent-workbench")
        .join("lauf")
        .join(ich.text());
    let vorher = ziel.exists();
    let (rc, aus, fehler) = rufe(&["laufordner", "anlegen", &ich.text()]);
    assert_eq!(rc, Some(64));
    assert_eq!(aus, "");
    assert!(fehler.starts_with("wb.projektwurzel_fehlt: "), "{fehler}");
    assert_eq!(ziel.exists(), vorher, "nothing is made");
}

#[cfg(windows)]
#[test]
fn version_endet_mit_0() {
    let (rc, aus, fehler) = rufe(&["--version"]);
    assert_eq!(rc, Some(0));
    assert_eq!(aus, format!("wb {}\n", werkbank_pruefen::wb::VERSION));
    assert_eq!(fehler, "");
}

#[cfg(windows)]
#[test]
fn pruefen_ist_rot_solange_nichts_gesammelt_wird() {
    // Collected is only `laufzeit`; with the C runtime in the system directory (the delivered build) it is green, so five checks
    // stay `nicht_pruefbar` and no line `pruef.laufzeit_` stands (decision of the orchestrator, 03.12.2026).
    let (rc, aus, _) = rufe(&["pruefen"]);
    assert_eq!(rc, Some(1));
    assert_eq!(aus.lines().count(), 6);
    assert!(!aus.contains("pruef.laufzeit_"), "{aus}");
    assert!(aus.ends_with("pruef.rot: 5 Befunde.\n"), "{aus}");
    let (rc, _, fehler) = rufe(&["pruefen", "x"]);
    assert_eq!(rc, Some(64));
    assert_eq!(
        fehler,
        "pruef.aufruf: Der Pruefbefehl kennt dieses Argument nicht.\n"
    );
}

/// The whole case of the run folder for the own account, once elevated and once as a standard user. As a standard user every
/// call ends with 77 before anything is looked up or made. Elevated: with `%ProgramData%\agent-workbench\lauf` of the package the
/// call makes the folder, which passes `verwaltet_oeffnen` with the own SID as reader, and next to it the log folder, which passes
/// `protokoll_oeffnen`; a second call ends with 73, and the test removes both again. Without the parent `protokoll\` of the package
/// the call makes the run folder and ends with 69 `wb.protokollordner`, also at the second call. Without `lauf\` the call ends with
/// 69 `wb.paketordner_fehlt`. A SID of a domain that does not exist ends with 69 `wb.konto_nicht_pruefbar` and makes nothing. The
/// test prints what it measured.
#[cfg(windows)]
#[test]
#[allow(clippy::print_stderr)]
fn laufordner_ganzfall_erhoeht_und_als_standardnutzer() {
    let hoch = winsys::erhoeht().expect("token");
    eprintln!("wb: GEMESSEN erhoeht={hoch}");
    let ich = winsys::eigene_sid().expect("own SID");
    let name = std::env::var("USERNAME").expect("USERNAME");
    if !hoch {
        for konto in [ich.text(), name, "S-1-5-21-1-2-3-1001".to_owned()] {
            let (rc, aus, fehler) =
                rufe(&["laufordner", "anlegen", &konto, "--projektwurzel", WURZEL]);
            assert_eq!(rc, Some(77));
            assert_eq!(aus, "");
            assert_eq!(
                fehler,
                "wb.nicht_erhoeht: Der Befehl verlangt die Rechte eines Administrators.\n"
            );
        }
        return;
    }
    let lauf = winsys::programmdaten()
        .expect("ProgramData")
        .join("agent-workbench")
        .join("lauf");
    let ziel = lauf.join(ich.text());
    let fremd = "S-1-5-21-1-2-3-1001";
    let (rc, _, fehler) = rufe(&["laufordner", "anlegen", fremd, "--projektwurzel", WURZEL]);
    assert_eq!(rc, Some(69));
    assert_eq!(
        fehler,
        "wb.konto_nicht_pruefbar: Das System kann das Konto der SID nicht pruefen.\n"
    );
    assert!(!lauf.join(fremd).exists(), "nothing is made");
    if !lauf.is_dir() {
        eprintln!("wb: GEMESSEN ohne Paketordner");
        let (rc, _, fehler) = rufe(&[
            "laufordner",
            "anlegen",
            &ich.text(),
            "--projektwurzel",
            WURZEL,
        ]);
        assert_eq!(rc, Some(69));
        assert_eq!(
            fehler,
            "wb.paketordner_fehlt: Der Ordner des Pakets fehlt; MSI reparieren oder neu installieren.\n"
        );
        assert!(!ziel.exists(), "nothing is made");
        return;
    }
    assert!(
        !ziel.exists(),
        "the run folder of the own account must not exist before the test"
    );
    // The log folder `protokoll\<SID>` next to it needs the parent `protokoll\` of the package. Without it the run folder is made and
    // the call ends with 69 `wb.protokollordner`, also at the second call (the run folder exists, the log folder is still missing).
    let eltern = lauf.parent().expect("level").join("protokoll");
    let protokoll = eltern.join(ich.text());
    assert!(
        !protokoll.exists(),
        "the log folder of the own account must not exist before the test"
    );
    if !eltern.is_dir() {
        let (rc, aus, fehler) = rufe(&["laufordner", "anlegen", &name, "--projektwurzel", WURZEL]);
        eprintln!("wb: GEMESSEN ohne protokoll\\ des Pakets");
        let zeile = "wb.protokollordner: Der Protokollordner der Person fehlt im Paket oder seine Liste weicht ab; nichts ist ueberschrieben.\n";
        assert_eq!(rc, Some(69), "{fehler}");
        assert_eq!(aus, "");
        assert_eq!(fehler, zeile);
        let griff = winsys::verwaltet_oeffnen(&ziel, winsys::Art::Ordner, &ich);
        assert!(griff.is_ok(), "{:?}", griff.err());
        drop(griff);
        let (rc, _, fehler) = rufe(&[
            "laufordner",
            "anlegen",
            &ich.text(),
            "--projektwurzel",
            WURZEL,
        ]);
        assert_eq!(rc, Some(69));
        assert_eq!(fehler, zeile);
        assert!(!protokoll.exists(), "no log folder in a weaker form");
        std::fs::remove_dir(&ziel).expect("remove the run folder");
        return;
    }
    ordnerstufe_mit_paket(&ich, &name, &ziel, &protokoll);
}

/// The branch "package installed" of [`laufordner_ganzfall_erhoeht_und_als_standardnutzer`]: elevated, both folders are missing.
#[cfg(windows)]
#[allow(clippy::print_stderr)]
fn ordnerstufe_mit_paket(
    ich: &winsys::Sid,
    name: &str,
    ziel: &std::path::Path,
    protokoll: &std::path::Path,
) {
    use werkbank_pruefen::wb::{Baustein, Echt, Ende, laufordner};
    // The stage of the folders through the library (decision of the orchestrator, 11.12.2026, B): the program goes on to the run
    // files after the folders, which this test process cannot reach (it is no `<Installation>\bin\wb.exe` and ends with 69
    // `wb.ort_fremd`); the whole flow of the files is measured by the VM case. alt: through the program, rc 0 and 73.
    assert_eq!(laufordner::anlegen(name, &Echt), Ok(()));
    let griff = winsys::verwaltet_oeffnen(ziel, winsys::Art::Ordner, ich);
    assert!(griff.is_ok(), "{:?}", griff.err());
    drop(griff);
    let griff = winsys::protokoll_oeffnen(protokoll, ich);
    assert!(griff.is_ok(), "{:?}", griff.err());
    drop(griff);
    // through the program the call with a project root ends with 69 after the folders and writes none of the three files
    let (rc, aus, fehler) = rufe(&[
        "laufordner",
        "anlegen",
        &ich.text(),
        "--projektwurzel",
        WURZEL,
    ]);
    eprintln!(
        "wb: GEMESSEN mit Projektwurzel rc={rc:?} {}",
        fehler.trim_end()
    );
    assert_eq!(rc, Some(69), "{fehler}");
    assert_eq!(aus, "");
    assert!(
        [
            Ende::Baustein(Baustein::Profil).zeile(),
            Ende::OrtFremd.zeile()
        ]
        .iter()
        .any(|z| fehler == format!("{z}\n")),
        "{fehler}"
    );
    for datei in ["lauf.json", "vorgabe.json", "einschluss.json"] {
        assert!(!ziel.join(datei).exists(), "{datei} is not written");
    }
    assert_eq!(laufordner::anlegen(&ich.text(), &Echt), Err(Ende::Besteht));
    std::fs::remove_dir(protokoll).expect("remove the log folder");
    std::fs::remove_dir(ziel).expect("remove the run folder");
}

/// A folder of the package above the run folder is missing: the real machine ends with 69 `wb.paketordner_fehlt` and makes
/// nothing, elevated or not (the parent is checked before the creation).
#[cfg(windows)]
#[test]
fn laufordner_ohne_paketordner_endet_mit_69() {
    use werkbank_pruefen::wb::{Echt, Ende, System};
    let oben = winsys::programmdaten()
        .expect("ProgramData")
        .join(format!("wb-ohne-paketordner-{}", std::process::id()));
    assert!(!oben.exists());
    let sid = winsys::Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
    let ziel = oben.join("lauf").join(sid.text());
    assert_eq!(
        Echt.laufordner_anlegen(ziel.to_str().expect("path"), &sid),
        Err(Ende::PaketordnerFehlt)
    );
    assert!(!oben.exists(), "nothing is made");
}

/// The level `%ProgramData%\agent-workbench` is a junction to a folder of the person with a folder `lauf` in it (decision of the
/// orchestrator, 01.12.2026): elevated, the call ends with 69 `wb.paketordner_unsicher` and makes nothing in the target. A test of
/// the Windows VM, ignored by default: it changes `%ProgramData%` and needs an elevated token and a machine without the level, so
/// it runs only in a clone that is thrown away (`cargo test -p werkbank-pruefen --test wb -- --ignored`). It removes what it made.
#[cfg(windows)]
#[test]
#[ignore = "Windows VM: changes %ProgramData%, needs an elevated token and no level"]
fn laufordner_bei_ebene_als_junction_endet_mit_69() {
    assert!(
        winsys::erhoeht().expect("token"),
        "the test needs an elevated token"
    );
    let ebene = winsys::programmdaten()
        .expect("ProgramData")
        .join("agent-workbench");
    assert!(
        std::fs::symlink_metadata(&ebene).is_err(),
        "the level must not exist before the test (only in a VM clone)"
    );
    let ziel = std::env::temp_dir().join(format!("wb-ebene-ziel-{}", std::process::id()));
    std::fs::create_dir_all(ziel.join("lauf")).expect("folder of the person");
    let st = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&ebene)
        .arg(&ziel)
        .status()
        .expect("mklink");
    assert!(st.success(), "mklink /J");
    let ich = winsys::eigene_sid().expect("own SID");
    let (rc, aus, fehler) = rufe(&[
        "laufordner",
        "anlegen",
        &ich.text(),
        "--projektwurzel",
        WURZEL,
    ]);
    let gemacht = ziel.join("lauf").join(ich.text()).exists();
    // the link goes first, its target after it
    std::fs::remove_dir(&ebene).expect("remove the junction");
    std::fs::remove_dir_all(&ziel).expect("remove the folder of the person");
    assert_eq!(rc, Some(69));
    assert_eq!(aus, "");
    assert_eq!(
        fehler,
        "wb.paketordner_unsicher: Der Ordner des Pakets ist umgelenkt oder nicht in der Hand der Administratoren; MSI reparieren oder neu installieren.\n"
    );
    assert!(!gemacht, "nothing is made in the target");
}

#[cfg(windows)]
#[test]
fn stelle_und_falsche_aufrufe_haben_ihren_code() {
    assert_eq!(rufe(&["stelle", "einrichten"]).0, Some(69));
    for a in [&[][..], &["laufordner", "anlegen"], &["hilfe"]] {
        let (rc, _, fehler) = rufe(a);
        assert_eq!(rc, Some(64), "{a:?}");
        assert_eq!(
            fehler,
            "wb.aufruf: Das Programm kennt diesen Aufruf nicht.\n"
        );
    }
}

/// An argument that is not Unicode (a lone surrogate) is no call of the program.
#[cfg(windows)]
#[test]
fn ein_argument_ohne_unicode_ist_ein_falscher_aufruf() {
    use std::os::windows::ffi::OsStringExt;
    let arg = std::ffi::OsString::from_wide(&[0xD800]);
    let aus = Command::new(BIN).arg(arg).output().expect("program starts");
    assert_eq!(aus.status.code(), Some(64));
}

/// The test build has no `lizenzen\sbom.cdx.json` beside its program folder: the call ends with 66.
#[cfg(windows)]
#[test]
fn lizenzen_ohne_stueckliste_endet_mit_66() {
    let (rc, aus, fehler) = rufe(&["lizenzen"]);
    assert_eq!(rc, Some(66));
    assert_eq!(aus, "");
    assert_eq!(
        fehler,
        "wb.stueckliste_fehlt: Die Stueckliste des Pakets fehlt oder ist nicht lesbar.\n"
    );
}

/// The parts of the real machine that exist: `%ProgramData%` and the path below it, and the lookup of an account.
#[cfg(windows)]
#[test]
fn die_echte_maschine_nennt_programdata_und_konten() {
    use werkbank_pruefen::wb::{Echt, Ende, System, laufordner};
    let basis = Echt.programmdaten().expect("ProgramData");
    let sid = winsys::Sid::aus_text("S-1-5-21-1-2-3-1001").expect("sid");
    let p = laufordner::pfad(&basis, &sid).expect("path");
    assert!(
        p.ends_with("\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001"),
        "{p}"
    );
    // SYSTEM and the groups are accounts, but not ones of a person; the own account is one.
    assert_eq!(Echt.konto_person("SYSTEM"), Err(Ende::KeinePerson));
    assert_eq!(laufordner::person("SYSTEM", &Echt), Err(Ende::KeinePerson));
    let mut gruppen = 0;
    for g in ["Administrators", "Administratoren", "Users", "Benutzer"] {
        if winsys::konto_sid(g).is_ok() {
            assert_eq!(Echt.konto_person(g), Err(Ende::KeinePerson), "{g}");
            gruppen += 1;
        }
    }
    assert!(gruppen >= 2, "two groups");
    let name = std::env::var("USERNAME").expect("USERNAME");
    assert_eq!(
        Echt.konto_person(&name),
        Ok(winsys::eigene_sid().expect("own SID"))
    );
    assert_eq!(
        Echt.konto_person("wb-konto-das-es-nicht-gibt-7f3a"),
        Err(Ende::KontoUnbekannt)
    );
    // a SID in text form: the own one is a person, the administrators are none, a SID of a domain that does not exist cannot be
    // judged
    let ich = winsys::eigene_sid().expect("own SID");
    assert_eq!(Echt.sid_person(&ich), Ok(()));
    assert_eq!(laufordner::person(&ich.text(), &Echt), Ok(ich));
    assert_eq!(
        Echt.sid_person(&winsys::Sid::administratoren()),
        Err(Ende::KeinePerson)
    );
    assert_eq!(Echt.sid_person(&sid), Err(Ende::KontoNichtPruefbar));
}
