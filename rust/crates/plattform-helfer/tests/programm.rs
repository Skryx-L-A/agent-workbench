//! The program `wb-helfer` as a whole: outside Windows it ends with one line and exit code 69; with an argument with 64.
//!
//! The path of the program comes from [`programm`], the rule of the crate `plattform` (`tests/programm.rs`): without the
//! variable `WB_TEST_PROGRAMME` it is the program of the build (`CARGO_BIN_EXE_wb-helfer`). With it, the value must be an
//! absolute folder, and only `<folder>\wb-helfer.exe` counts (`wb-helfer` plus `std::env::consts::EXE_SUFFIX`): a test
//! program copied into a VM finds the program there, without the build folder of the build machine. A value that is not
//! absolute, or a folder without the program, makes the test red; there is no fallback to the build folder and no skip.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The variable that names the folder of the programs under test.
const PROGRAMME: &str = "WB_TEST_PROGRAMME";

/// The path of `wb-helfer` for the value `wert` of [`PROGRAMME`]; the error says why the value does not hold.
fn programm_aus(wert: Option<OsString>) -> Result<PathBuf, String> {
    let Some(wert) = wert else {
        return Ok(PathBuf::from(env!("CARGO_BIN_EXE_wb-helfer")));
    };
    let ordner = Path::new(&wert);
    if !ordner.is_absolute() {
        return Err(format!(
            "{PROGRAMME}={} ist kein absoluter Ordner",
            ordner.display()
        ));
    }
    let datei = ordner.join(format!("wb-helfer{}", std::env::consts::EXE_SUFFIX));
    if !datei.is_file() {
        return Err(format!(
            "{PROGRAMME}: {} fehlt; kein Rueckfall auf den Bauordner",
            datei.display()
        ));
    }
    Ok(datei)
}

/// The program under test (see the module); panics with the reason when [`PROGRAMME`] does not hold.
fn programm() -> PathBuf {
    programm_aus(std::env::var_os(PROGRAMME)).unwrap_or_else(|e| panic!("{e}"))
}

/// Outside Windows there is no admin helper: one line and exit code 69, and nothing on stdout.
#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_endet_das_programm_mit_69() {
    let aus = Command::new(programm()).output().expect("Start");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert_eq!(
        String::from_utf8_lossy(&aus.stderr),
        "wb-helfer: der Admin-Helfer läuft nur unter Windows (als Dienst wb-helfer)\n"
    );
}

/// Under Windows the service control manager starts the program; a test program is not it, so the dispatcher fails with one
/// line and the same exit code 69.
#[cfg(windows)]
#[test]
fn unter_windows_ohne_dienststeuerung_endet_das_programm_mit_69() {
    let aus = Command::new(programm()).output().expect("Start");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    let zeile = String::from_utf8_lossy(&aus.stderr);
    assert!(
        zeile.starts_with("wb-helfer: nur als Windows-Dienst startbar"),
        "{zeile}"
    );
}

/// Every call with an argument is a usage error (64), on every system: the helper has no mode of its own.
#[test]
fn jeder_aufruf_mit_argument_ist_ein_aufruffehler() {
    for argumente in [
        &["--einrichten"][..],
        &["--entfernen"],
        &["--hilfe"],
        &["x"],
        &["--einrichten", "--erst"],
    ] {
        let aus = Command::new(programm())
            .args(argumente)
            .output()
            .expect("Start");
        assert_eq!(aus.status.code(), Some(64), "{argumente:?}");
        assert_eq!(aus.stdout, Vec::<u8>::new());
        assert_eq!(
            String::from_utf8_lossy(&aus.stderr),
            "wb-helfer: kein Argument erwartet\n",
            "{argumente:?}"
        );
    }
}

/// The rule of [`PROGRAMME`] itself: a relative value and a folder without the program are red with a clear reason; a folder
/// with the program gives exactly that file; without the variable the program of the build.
#[test]
fn regel_der_programmvariable() {
    assert_eq!(
        programm_aus(None),
        Ok(PathBuf::from(env!("CARGO_BIN_EXE_wb-helfer")))
    );
    assert_eq!(
        programm_aus(Some(OsString::from("tests"))),
        Err("WB_TEST_PROGRAMME=tests ist kein absoluter Ordner".to_owned())
    );
    let leer = std::env::temp_dir().join(format!("helfer-programme-leer-{}", std::process::id()));
    std::fs::create_dir_all(&leer).expect("Ordner");
    let datei = leer.join(format!("wb-helfer{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(
        programm_aus(Some(leer.clone().into_os_string())),
        Err(format!(
            "WB_TEST_PROGRAMME: {} fehlt; kein Rueckfall auf den Bauordner",
            datei.display()
        ))
    );
    // a folder with the program gives that file, not the one of the build
    std::fs::copy(env!("CARGO_BIN_EXE_wb-helfer"), &datei).expect("Kopie");
    assert_eq!(programm_aus(Some(leer.clone().into_os_string())), Ok(datei));
    let _ = std::fs::remove_dir_all(&leer);
}
