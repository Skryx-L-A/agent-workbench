//! The program `einschluss-loeschen` outside Windows: it is not available there and ends with 2 and one line on stderr, whatever
//! the arguments. The order itself is tested in `src/loeschen_win/tests.rs`; its Windows part runs in the VM.

#[cfg(not(windows))]
#[test]
fn ausserhalb_von_windows_nicht_verfuegbar() {
    let aus = std::process::Command::new(env!("CARGO_BIN_EXE_einschluss-loeschen"))
        .arg(r"C:\Users\beispiel\Projekte\projekt")
        .output()
        .expect("start");
    assert_eq!(aus.status.code(), Some(2));
    assert_eq!(
        aus.stderr,
        b"einschluss-loeschen: nicht verfuegbar: only on Windows\n"
    );
    assert_eq!(aus.stdout, b"");
}
