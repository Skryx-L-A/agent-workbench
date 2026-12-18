//! The program `einschluss-weiter` for the tests that start a real enclosure (`einschluss.rs`, `paket.rs`).
//!
//! `cargo test -p lauf` does not build a program of the crate `einschluss`. The tests therefore take it, in this
//! order: next to the test program (a build with `cargo build -p einschluss --bins` in the same target folder), else
//! where `LAUF_TEST_WEITER` names it, else they build it here once, in an own target folder below the target folder of
//! cargo. The last way is for a tree copied by `cargo mutants`, whose baseline builds only the package `lauf`: without
//! it, the baseline of `cargo mutants -p lauf --features pruefbau` ended red with "build einschluss-weiter first" in 7
//! tests of `einschluss.rs` (measured on peer, 03.12.2026). The own target folder keeps the build off the lock of the
//! running `cargo test`; the build is `--locked` and `--offline`. A failed build ends the test red with the output of
//! cargo; nothing is skipped.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The program `einschluss-weiter`; `lauf` is the path of the program `werkbank-lauf` of this build.
pub fn weiter(lauf: &str) -> PathBuf {
    static GEBAUT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let ziel = Path::new(lauf).parent().expect("target");
    let neben = ziel.join("einschluss-weiter");
    if neben.is_file() {
        return neben;
    }
    if let Some(p) = std::env::var_os("LAUF_TEST_WEITER") {
        let p = PathBuf::from(p);
        assert!(
            p.is_file(),
            "build einschluss-weiter first: {}",
            p.display()
        );
        return p;
    }
    match GEBAUT.get_or_init(|| bauen(ziel)) {
        Ok(p) => p.clone(),
        Err(grund) => panic!("build einschluss-weiter: {grund}"),
    }
}

/// Builds `einschluss-weiter` in `<target>/vorbau-weiter`, next to the folder of the profile in `ziel`.
fn bauen(ziel: &Path) -> Result<PathBuf, String> {
    let eigenes = ziel
        .parent()
        .ok_or_else(|| format!("no target folder above {}", ziel.display()))?
        .join("vorbau-weiter");
    // The folder of the package from the environment that cargo sets for the test process, not the one of the
    // build: a test program that cargo mutants built in its copy of the tree with the same target folder stays fresh
    // for cargo and would name the copy (measured on peer, 03.12.2026: "manifest path ... does not exist").
    let paket = std::env::var_os("CARGO_MANIFEST_DIR")
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
    let manifest = paket.join("../../Cargo.toml");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let aus = Command::new(cargo)
        .args([
            "build",
            "--locked",
            "--offline",
            "-p",
            "einschluss",
            // the test build of the cell: its exception for the stand-in harnesses that are shell scripts
            "--features",
            "pruefbau",
            "--bin",
            "einschluss-weiter",
            // the tool cell next to it, which `gemeinsam::kopie` puts into the world with the forwarder
            "--bin",
            "werkbank-zelle",
            "--manifest-path",
        ])
        .arg(&manifest)
        .env("CARGO_TARGET_DIR", &eigenes)
        .output()
        .map_err(|e| format!("cargo does not start: {e}"))?;
    if !aus.status.success() {
        return Err(format!(
            "cargo build ended with {}: {}",
            aus.status,
            String::from_utf8_lossy(&aus.stderr)
        ));
    }
    let p = eigenes.join("debug").join("einschluss-weiter");
    if p.is_file() {
        Ok(p)
    } else {
        Err(format!("cargo build left no program at {}", p.display()))
    }
}
