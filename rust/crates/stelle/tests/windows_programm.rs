//! The program under Windows (contract 6, section 16.8): the reason `plattform_gesperrt` falls away with the build, and `main` hands
//! the process to the service of `stelle::sys::windows`. The service runs only under the service control manager, so this test
//! reads the source of the program on every system; under Windows it also binds the function the program calls.

fn quelle() -> String {
    let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("bin")
        .join("werkbank-stelle.rs");
    std::fs::read_to_string(pfad).expect("source")
}

#[test]
fn unter_windows_startet_der_dienst_statt_eines_festen_endes() {
    let q = quelle();
    assert!(!q.contains("plattform_gesperrt"));
    assert!(!q.contains("cfg(not(unix))"));
    assert!(q.contains(
        "#[cfg(windows)]\nfn main() -> ExitCode {\n    stelle::sys::windows::programm()\n}\n"
    ));
    // the Unix program is unchanged: the call with `--konfig` and the line of the reason
    assert!(q.contains("#[cfg(unix)]\nfn main() -> ExitCode {\n"));
    assert!(q.contains("eprintln!(\"werkbank-stelle: {grund}\");"));
}

#[cfg(windows)]
#[test]
fn das_programm_unter_windows_ist_der_dienst() {
    let programm: fn() -> std::process::ExitCode = stelle::sys::windows::programm;
    let _ = programm;
}
