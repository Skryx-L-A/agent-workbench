//! `wb-dienst --version` (contract `dienst`, section 2; decision of the orchestrator, 03.12.2026): one line `wb-dienst <version>` on
//! standard output, exit code 0, in the delivered build and in the test build; the argument is never read as a start file.
#![cfg(any(unix, windows))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_wb-dienst");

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
    let p = std::env::temp_dir().join(format!("wb-dienst-fassung-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir(&p).expect("own folder");
    p
}

#[test]
fn the_flag_version_prints_one_line_with_the_version_of_the_crate() {
    let ort = ordner("zeile");
    let (code, aus, fehler) = aufrufen(&ort, &["--version"]);
    assert_eq!(code, Some(0), "{fehler}");
    assert_eq!(aus, format!("wb-dienst {}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(fehler, "", "nothing on standard error");
    // it leaves nothing behind in the folder it ran in
    assert_eq!(fs::read_dir(&ort).expect("folder").count(), 0);
    fs::remove_dir_all(&ort).expect("remove own folder");
}

#[test]
fn the_flag_version_is_never_read_as_a_start_file() {
    // A file named `--version` stands in the working folder. Read as a start file, `{}` is an invalid start file (exit code 2).
    let ort = ordner("startdatei");
    fs::write(ort.join("--version"), "{}").expect("file");
    let (code, aus, fehler) = aufrufen(&ort, &["--version"]);
    assert_eq!(code, Some(0), "{fehler}");
    assert_eq!(aus, format!("wb-dienst {}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(fehler, "");
    // Counter-check: the same file by a path is read as the start file and refused, so the file would have been found.
    let pfad = format!(".{}--version", std::path::MAIN_SEPARATOR);
    let (code, aus, fehler) = aufrufen(&ort, &[&pfad]);
    assert_eq!(code, Some(2), "{fehler}");
    assert_eq!(aus, "", "nothing on standard output");
    assert!(fehler.starts_with("wb-dienst: "), "{fehler}");
    fs::remove_dir_all(&ort).expect("remove own folder");
}

#[test]
fn the_flag_version_with_more_arguments_is_the_fault_of_usage() {
    let ort = ordner("mehr");
    for args in [&["--version", "x"][..], &["x", "--version"][..]] {
        let (code, aus, fehler) = aufrufen(&ort, args);
        assert_eq!((code, aus.as_str()), (Some(2), ""), "{args:?}: {fehler}");
        assert_eq!(
            fehler, "wb-dienst: Aufruf: wb-dienst <startdatei.json>\n",
            "{args:?}"
        );
    }
    fs::remove_dir_all(&ort).expect("remove own folder");
}
