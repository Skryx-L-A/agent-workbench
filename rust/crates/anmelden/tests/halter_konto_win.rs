//! An account outside `konten` of the holder under Windows (contract anmelden, section 3d, option b): the pipe `wb-halter` lets only
//! the accounts of `konten` connect, so `werkbank-anmelden copilot --neu` of another account fails at the connection and ends with
//! 22 `anmelden.halter_fehlt` (not 23 `anmelden.halter_abgelehnt`).
//!
//! The test needs the holder as a running service whose `konten` does not name the account of this test. It cannot read
//! `halter.json` (only the administrators, `SYSTEM` and the holder read it), so the set-up says so with the variable
//! [`VORAUSSETZUNG`]; the test then checks that the pipe is there, since a missing holder gives 22 as well. Without the variable
//! it ends with a `NICHT GEMESSEN` line on stderr.

#![cfg(windows)]
#![allow(clippy::print_stderr)]

use std::process::{Command, Stdio};
use std::time::Instant;

const BIN: &str = env!("CARGO_BIN_EXE_werkbank-anmelden");

/// The program under test: `werkbank-anmelden.exe` next to this test program when it lies there (a copy of the build in the VM,
/// where the folder of the build does not exist), otherwise the program of the build.
fn programm() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|t| t.parent().map(|o| o.join("werkbank-anmelden.exe")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| std::path::PathBuf::from(BIN))
}

/// Set by the set-up of the VM to `1` when the holder runs as a service with a list `konten` that does not name the own account.
const VORAUSSETZUNG: &str = "WB_TEST_HALTER_OHNE_EIGENES_KONTO";

/// Whether the pipe `wb-halter` exists, read from the list of pipes (the list opens no instance of the pipe).
fn pipe_da() -> bool {
    std::fs::read_dir(r"\\.\pipe\").is_ok_and(|eintraege| {
        eintraege.flatten().any(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| n.eq_ignore_ascii_case("wb-halter"))
        })
    })
}

#[test]
fn ein_konto_ausserhalb_von_konten_endet_mit_22_halter_fehlt() {
    if std::env::var_os(VORAUSSETZUNG).as_deref() != Some(std::ffi::OsStr::new("1")) {
        eprintln!(
            "halter_konto: NICHT GEMESSEN, {VORAUSSETZUNG} ist nicht 1; der Fall braucht den Halter als Dienst mit einer Liste \
             konten ohne das eigene Konto"
        );
        return;
    }
    assert!(
        pipe_da(),
        "{VORAUSSETZUNG}=1, but the pipe wb-halter is missing: a missing holder gives 22 as well, so nothing would be measured"
    );
    let beginn = Instant::now();
    let programm = programm();
    eprintln!("halter_konto: Programm {}", programm.display());
    let aus = Command::new(&programm)
        .args(["copilot", "--neu"])
        .stdin(Stdio::null())
        .output()
        .expect("werkbank-anmelden");
    let fehler = String::from_utf8_lossy(&aus.stderr);
    eprintln!(
        "halter_konto: GEMESSEN rc={:?} nach {} ms, stderr={fehler:?}",
        aus.status.code(),
        beginn.elapsed().as_millis()
    );
    assert_eq!(aus.status.code(), Some(22), "{fehler}");
    assert!(fehler.contains("anmelden.halter_fehlt"), "{fehler}");
    assert!(!fehler.contains("anmelden.halter_abgelehnt"), "{fehler}");
}
