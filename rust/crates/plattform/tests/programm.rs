//! The program `wb-plattform` as a whole: outside Windows it ends with one line and exit code 69; with an argument with 64.
//!
//! The path of the program comes from [`programm`]. Without the variable `WB_TEST_PROGRAMME` it is the program of the build
//! (`CARGO_BIN_EXE_wb-plattform`). With it, the value must be an absolute folder, and only `<folder>\wb-plattform.exe` counts
//! (`wb-plattform` plus `std::env::consts::EXE_SUFFIX`): a test program copied into a VM finds the program there, without the
//! build folder of the build machine. A value that is not absolute, or a folder without the program, makes the test red; there
//! is no fallback to the build folder and no skip.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The variable that names the folder of the programs under test.
const PROGRAMME: &str = "WB_TEST_PROGRAMME";

/// The path of `wb-plattform` for the value `wert` of [`PROGRAMME`]; the error says why the value does not hold.
fn programm_aus(wert: Option<OsString>) -> Result<PathBuf, String> {
    let Some(wert) = wert else {
        return Ok(PathBuf::from(env!("CARGO_BIN_EXE_wb-plattform")));
    };
    let ordner = Path::new(&wert);
    if !ordner.is_absolute() {
        return Err(format!(
            "{PROGRAMME}={} ist kein absoluter Ordner",
            ordner.display()
        ));
    }
    let datei = ordner.join(format!("wb-plattform{}", std::env::consts::EXE_SUFFIX));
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

#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_endet_das_programm_mit_69() {
    let aus = Command::new(programm()).output().expect("Start");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert_eq!(
        String::from_utf8_lossy(&aus.stderr),
        "wb-plattform: der Plattformdienst läuft nur unter Windows (als Dienst wb-plattform)\n"
    );
}

/// Every call outside the six forms is a usage error (64), on every system. alt: every argument was one, with the line
/// "kein Argument erlaubt; der Dienststeuerungs-Manager startet das Programm ohne Argumente".
#[test]
fn ein_unbekannter_aufruf_ist_ein_aufruffehler() {
    for argumente in [
        &["--konsole"][..],
        &["--erst"],
        &["--einrichten", "--rollback"],
        &["--entfernen", "--erst"],
        &["--einrichten", "--alles"],
        &["--entfernen", "--alles", "--rollback"],
        &["--einrichten", "--erst", "x"],
    ] {
        let aus = Command::new(programm())
            .args(argumente)
            .output()
            .expect("Start");
        assert_eq!(aus.status.code(), Some(64), "{argumente:?}");
        assert_eq!(aus.stdout, Vec::<u8>::new());
        assert_eq!(
            String::from_utf8_lossy(&aus.stderr),
            "wb-plattform: unbekannter Aufruf; erlaubt sind kein Argument (Dienst), --einrichten [--erst] und --entfernen [--rollback | --alles]\n"
        );
    }
}

/// Outside Windows the five forms of the setup end with one line and 69, and touch nothing.
#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_endet_die_einrichtung_mit_69() {
    for argumente in [
        &["--einrichten"][..],
        &["--einrichten", "--erst"],
        &["--entfernen"],
        &["--entfernen", "--rollback"],
        &["--entfernen", "--alles"],
    ] {
        let aus = Command::new(programm())
            .args(argumente)
            .output()
            .expect("Start");
        assert_eq!(aus.status.code(), Some(69), "{argumente:?}");
        assert_eq!(aus.stdout, Vec::<u8>::new());
        assert_eq!(
            String::from_utf8_lossy(&aus.stderr),
            "wb-plattform: die Einrichtung läuft nur unter Windows (als SYSTEM, aus dem Installer)\n"
        );
    }
}

/// The rule of [`PROGRAMME`] itself: an empty folder and a relative value are red with a clear reason; a folder with the
/// program gives exactly that file; without the variable the program of the build.
#[test]
fn regel_der_programmvariable() {
    assert_eq!(
        programm_aus(None),
        Ok(PathBuf::from(env!("CARGO_BIN_EXE_wb-plattform")))
    );
    let leer =
        std::env::temp_dir().join(format!("plattform-programme-leer-{}", std::process::id()));
    std::fs::create_dir_all(&leer).expect("folder");
    let datei = leer.join(format!("wb-plattform{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(
        programm_aus(Some(leer.clone().into_os_string())),
        Err(format!(
            "WB_TEST_PROGRAMME: {} fehlt; kein Rueckfall auf den Bauordner",
            datei.display()
        ))
    );
    assert_eq!(
        programm_aus(Some(OsString::from("relativ"))),
        Err("WB_TEST_PROGRAMME=relativ ist kein absoluter Ordner".to_owned())
    );
    assert_eq!(
        programm_aus(Some(OsString::new())),
        Err("WB_TEST_PROGRAMME= ist kein absoluter Ordner".to_owned())
    );
    std::fs::write(&datei, b"").expect("file");
    assert_eq!(programm_aus(Some(leer.clone().into_os_string())), Ok(datei));
    std::fs::remove_dir_all(&leer).expect("remove");
}
