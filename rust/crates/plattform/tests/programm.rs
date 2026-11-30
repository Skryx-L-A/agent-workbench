//! The program `wb-plattform` as a whole: outside Windows it ends with one line and exit code 69; with an argument with 64.

use std::process::Command;

#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_endet_das_programm_mit_69() {
    let aus = Command::new(env!("CARGO_BIN_EXE_wb-plattform"))
        .output()
        .expect("Start");
    assert_eq!(aus.status.code(), Some(69));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert_eq!(
        String::from_utf8_lossy(&aus.stderr),
        "wb-plattform: der Plattformdienst läuft nur unter Windows (als Dienst wb-plattform)\n"
    );
}

#[test]
fn ein_argument_ist_ein_aufruffehler() {
    let aus = Command::new(env!("CARGO_BIN_EXE_wb-plattform"))
        .arg("--konsole")
        .output()
        .expect("Start");
    assert_eq!(aus.status.code(), Some(64));
    assert_eq!(aus.stdout, Vec::<u8>::new());
    assert_eq!(
        String::from_utf8_lossy(&aus.stderr),
        "wb-plattform: kein Argument erlaubt; der Dienststeuerungs-Manager startet das Programm ohne Argumente\n"
    );
}
