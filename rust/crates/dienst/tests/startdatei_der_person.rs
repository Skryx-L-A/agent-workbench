//! The fixed call of the package under Windows, `wb-dienst.exe --startdatei-der-person` (contract `dienst`, Nachtrag "Fester Aufruf
//! unter Windows"; decision of the orchestrator, 16.12.2026). The argument stands alone. With another argument, and under Unix at
//! all, the program ends with exit code 2 and one fixed line; it reads no start file and starts nothing. The start under Windows
//! is checked by the cases of `sys::windows::person_tests`.
#![cfg(any(unix, windows))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_wb-dienst");

/// The line of a wrong use.
fn zeile() -> String {
    format!("wb-dienst: {}\n", dienst::PERSON_AUFRUF_FALSCH)
}

/// Runs the program in `ort` with the arguments, an empty environment (plus `SystemRoot` under Windows) and no input; returns the
/// exit code, standard output and standard error.
fn aufrufen(ort: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let mut befehl = Command::new(BIN);
    befehl.args(args).current_dir(ort).env_clear();
    if let Some(wurzel) = std::env::var_os("SystemRoot") {
        befehl.env("SystemRoot", wurzel);
    }
    let aus = befehl
        .stdin(Stdio::null())
        .output()
        .expect("the program runs");
    (
        aus.status.code(),
        String::from_utf8_lossy(&aus.stdout).into_owned(),
        String::from_utf8_lossy(&aus.stderr).into_owned(),
    )
}

/// An own empty folder for one test, named after the test and the process.
fn ordner(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("wb-dienst-person-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir(&p).expect("own folder");
    p
}

#[test]
fn das_argument_mit_einem_pfad_ist_exit_2_mit_der_festen_zeile() {
    let ort = ordner("pfad");
    // a start file that would be valid in its form is never read
    fs::write(ort.join("start.json"), b"{}").expect("file");
    for args in [
        &["--startdatei-der-person", "start.json"][..],
        &["start.json", "--startdatei-der-person"][..],
        &["--startdatei-der-person", "--startdatei-der-person"][..],
        &["--version", "--startdatei-der-person"][..],
    ] {
        let (code, aus, fehler) = aufrufen(&ort, args);
        assert_eq!(code, Some(2), "{args:?}: {fehler}");
        assert_eq!(aus, "", "{args:?}");
        assert_eq!(fehler, zeile(), "{args:?}");
    }
    // nothing was made in the folder
    assert_eq!(fs::read_dir(&ort).expect("folder").count(), 1);
    fs::remove_dir_all(&ort).expect("remove own folder");
}

#[cfg(unix)]
#[test]
fn unter_unix_gibt_es_den_festen_aufruf_nicht() {
    let ort = ordner("unix");
    let (code, aus, fehler) = aufrufen(&ort, &["--startdatei-der-person"]);
    assert_eq!(code, Some(2), "{fehler}");
    assert_eq!(aus, "");
    assert_eq!(fehler, zeile());
    assert_eq!(fs::read_dir(&ort).expect("folder").count(), 0);
    fs::remove_dir_all(&ort).expect("remove own folder");
}

#[test]
fn ohne_das_argument_bleibt_alles_wie_bisher() {
    let ort = ordner("ohne");
    let (code, aus, _) = aufrufen(&ort, &["--version"]);
    assert_eq!(code, Some(0));
    assert_eq!(aus, format!("wb-dienst {}\n", env!("CARGO_PKG_VERSION")));
    let (code, _, fehler) = aufrufen(&ort, &[]);
    assert_eq!(code, Some(2));
    assert_ne!(
        fehler,
        zeile(),
        "the usage line of `programm`, not of the fixed call"
    );
    fs::remove_dir_all(&ort).expect("remove own folder");
}
