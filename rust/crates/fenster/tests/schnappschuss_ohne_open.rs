//! The snapshot tests never start a program (no viewer, no `xdg-open`, no `/usr/bin/open`).
//!
//! `egui_kittest` 0.37.0 calls the package `open` in exactly two places: `debug_open_snapshot` (`snapshot.rs`, a method the
//! caller has to call, marked `#[deprecated]`) and the finished recording of the feature `video` (`recording.rs`, option
//! `open`). A failed comparison writes `<name>.new.png` and `<name>.diff.png` and panics; it opens nothing, and `kittest.toml`
//! has no option for it. So the switch is off as long as neither place can be reached, and this test holds both shut: the
//! feature `video` is not named in `Cargo.toml`, and no source of this crate calls `debug_open_snapshot` or `open::`.
//!
//! The limit: the test only searches the text, so a call through an alias (`use open as o`) or `Command::new("open")` is not found.
//!
//! `tests/schnappschuss_open_gegenprobe.sh` is the counter-test: it runs a failing snapshot test with a reference that is wrong on
//! purpose and shows that no program was started.

use std::fs;
use std::path::{Path, PathBuf};

/// The folder of this crate, read when the test runs (not built in with `env!`): cargo reuses a built test program for a copy of
/// the crate in another folder, and a folder built in would then point at the old one.
fn wurzel() -> PathBuf {
    PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .expect("cargo sets CARGO_MANIFEST_DIR when it runs the test"),
    )
}

/// All `.rs` files below `dir`, sorted.
fn quelltexte(dir: &Path, aus: &mut Vec<PathBuf>) {
    let mut eintraege: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the folder can be read")
        .map(|e| e.expect("a folder entry").path())
        .collect();
    eintraege.sort();
    for pfad in eintraege {
        if pfad.is_dir() {
            quelltexte(&pfad, aus);
        } else if pfad.extension().is_some_and(|e| e == "rs") {
            aus.push(pfad);
        }
    }
}

#[test]
fn feature_video_is_not_named() {
    let toml = fs::read_to_string(wurzel().join("Cargo.toml")).expect("Cargo.toml of the crate");
    let zeile = toml
        .lines()
        .find(|z| z.trim_start().starts_with("egui_kittest"))
        .expect("the dev-dependency egui_kittest");
    assert!(
        !zeile.contains("video") && zeile.contains("default-features = false"),
        "egui_kittest must stay without default features and without the feature `video` (it opens the recording): {zeile}"
    );
}

#[test]
fn no_source_calls_open() {
    let wurzel = wurzel();
    let mut dateien = Vec::new();
    quelltexte(&wurzel.join("src"), &mut dateien);
    quelltexte(&wurzel.join("tests"), &mut dateien);
    // The words are cut in two so that the code of this file does not contain them itself.
    let verboten = [concat!("debug_", "open_snapshot"), concat!("open", "::")];
    let mut funde = Vec::new();
    for datei in &dateien {
        let text = fs::read_to_string(datei).expect("a source file");
        for (nr, zeile) in text.lines().enumerate() {
            let code = zeile.split("//").next().unwrap_or("");
            if verboten.iter().any(|v| code.contains(v)) {
                funde.push(format!("{}:{}: {}", datei.display(), nr + 1, zeile.trim()));
            }
        }
    }
    assert!(
        funde.is_empty(),
        "a snapshot test must not start a program, but these lines call `open`: {funde:#?}"
    );
}
