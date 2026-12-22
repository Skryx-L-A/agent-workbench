//! `wb pruefen …` under Linux runs the program `werkbank-pruefen` from the folder of `wb` (contract `rust/spec/paket`, section "Das
//! Programm wb unter Linux"). Each test copies `wb` into an own folder below the temporary folder and puts a stand-in
//! `werkbank-pruefen` beside it; nothing is written to `/usr/bin`.
#![cfg(target_os = "linux")]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

const WB: &str = env!("CARGO_BIN_EXE_wb");
const WERKBANK_PRUEFEN: &str = env!("CARGO_BIN_EXE_werkbank-pruefen");

/// The tests write executables and start them. A process started while one of those files is still open for writing would fail
/// with "text file busy", so the tests of this file run one after another.
static REIHE: Mutex<()> = Mutex::new(());

/// An own folder below the temporary folder, removed when the test ends.
struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Ordner {
        let pfad = std::env::temp_dir().join(format!("wb-pruefen-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pfad);
        std::fs::create_dir_all(&pfad).expect("own folder");
        Ordner(pfad)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A copy of `wb` in `ordner`. A copy and not a link: the program finds its folder through `/proc/self/exe`, which names the
/// real file.
fn wb_kopie(ordner: &Path) -> PathBuf {
    let pfad = ordner.join("wb");
    std::fs::copy(WB, &pfad).expect("copy of wb");
    pfad
}

/// A stand-in `werkbank-pruefen` beside the copy: a shell script with the given body, executable for its owner.
fn stellvertreter(ordner: &Path, rumpf: &str) {
    let pfad = ordner.join("werkbank-pruefen");
    std::fs::write(&pfad, format!("#!/bin/sh\n{rumpf}\n")).expect("stand-in");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o755)).expect("mode");
}

fn sperre() -> std::sync::MutexGuard<'static, ()> {
    REIHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The arguments and the exit code go through; standard output and standard error are passed on.
#[test]
fn argumente_und_ausgabe_gehen_durch_und_der_code_kommt_zurueck() {
    let _r = sperre();
    let o = Ordner::neu("durch");
    let wb = wb_kopie(&o.0);
    stellvertreter(
        &o.0,
        "for x in \"$@\"; do echo \"[$x]\"; done\necho fehler >&2\nexit 7",
    );
    let aus = Command::new(&wb)
        .args(["pruefen", "--vor-entfernen", "a b"])
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(7));
    assert_eq!(aus.stdout, b"[--vor-entfernen]\n[a b]\n");
    assert_eq!(aus.stderr, b"fehler\n");
}

/// Standard input is inherited: the stand-in reads a line that the caller writes.
#[test]
fn stdin_wird_geerbt() {
    let _r = sperre();
    let o = Ordner::neu("eingabe");
    let wb = wb_kopie(&o.0);
    stellvertreter(&o.0, "read zeile\necho \"gelesen: $zeile\"");
    let mut kind = Command::new(&wb)
        .arg("pruefen")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("program starts");
    {
        let mut ein = kind.stdin.take().expect("stdin of the child");
        ein.write_all(b"hallo\n").expect("write to stdin");
    }
    let aus = kind.wait_with_output().expect("program ends");
    assert_eq!(aus.status.code(), Some(0));
    assert_eq!(aus.stdout, b"gelesen: hallo\n");
}

/// A program that ends by a signal gives the exit code 70.
#[test]
fn ein_signal_gibt_70() {
    let _r = sperre();
    let o = Ordner::neu("signal");
    let wb = wb_kopie(&o.0);
    stellvertreter(&o.0, "kill -KILL $$");
    let aus = Command::new(&wb)
        .arg("pruefen")
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(70));
    assert_eq!(aus.stdout, b"");
}

/// A missing `werkbank-pruefen` gives the fixed line on standard error and 127; no path in it.
#[test]
fn fehlendes_programm_gibt_127_und_die_feste_zeile() {
    let _r = sperre();
    let o = Ordner::neu("fehlt");
    let wb = wb_kopie(&o.0);
    let aus = Command::new(&wb)
        .args(["pruefen", "--help"])
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(127));
    assert_eq!(aus.stdout, b"");
    assert_eq!(aus.stderr, b"wb: werkbank-pruefen fehlt\n");
}

/// A `werkbank-pruefen` that is there but cannot be started (no execute bit) gives the same line and 127.
#[test]
fn nicht_startbares_programm_gibt_127_und_die_feste_zeile() {
    let _r = sperre();
    let o = Ordner::neu("nicht-startbar");
    let wb = wb_kopie(&o.0);
    let pfad = o.0.join("werkbank-pruefen");
    std::fs::write(&pfad, "keine Programmdatei\n").expect("stand-in");
    std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o644)).expect("mode");
    let aus = Command::new(&wb)
        .arg("pruefen")
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(127));
    assert_eq!(aus.stdout, b"");
    assert_eq!(aus.stderr, b"wb: werkbank-pruefen fehlt\n");
}

/// With the real `werkbank-pruefen` beside the copy: `--help` and `-h` print the help and end with 0, and an unknown argument
/// keeps its line `pruef.aufruf` with 64. No check runs (both calls end before the checks).
#[test]
fn echtes_programm_hilfe_und_unbekanntes_argument() {
    let _r = sperre();
    let o = Ordner::neu("echt");
    let wb = wb_kopie(&o.0);
    std::fs::copy(WERKBANK_PRUEFEN, o.0.join("werkbank-pruefen"))
        .expect("copy of werkbank-pruefen");
    for a in ["--help", "-h"] {
        let aus = Command::new(&wb)
            .args(["pruefen", a])
            .output()
            .expect("program starts");
        assert_eq!(aus.status.code(), Some(0), "{a}");
        assert_eq!(aus.stderr, b"", "{a}");
        let text = String::from_utf8(aus.stdout).expect("utf-8");
        assert!(text.starts_with("werkbank-pruefen: "), "{text}");
        assert!(text.contains("--vor-entfernen"), "{text}");
        assert!(text.contains("--programmordner <heim> <ordner>"), "{text}");
    }
    let aus = Command::new(&wb)
        .args(["pruefen", "x"])
        .output()
        .expect("program starts");
    assert_eq!(aus.status.code(), Some(64));
    assert_eq!(aus.stdout, b"");
    assert_eq!(
        aus.stderr,
        b"pruef.aufruf: Der Pruefbefehl kennt dieses Argument nicht.\n"
    );
}
