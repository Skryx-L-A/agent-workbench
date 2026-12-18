//! The git calls of the service for the field `git` (contract `dienst`, Nachtrag 15.12.2026 "Feld `git` der Startdatei einer Sitzung",
//! point 6): this crate does not depend on `lauf`, so `src/git_feld.rs` holds copies of the fixed values of the git calls of "Lauf
//! starten" (`GIT`, `UMGEBUNG`, `FESTE_WERTE`), of the place of its configuration (`KONFIG_PFAD`) and of the names in its state folder
//! (`EINTRAEGE`, `AUSGABE`). This test binds the copies to the sources on every system: it reads both files at run time (no
//! `include_str!`, which the export chain cannot follow) and compares the values. A missing file or constant makes it red; nothing is
//! skipped.

use std::fs;
use std::path::Path;

fn lesen(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{} nicht lesbar: {e}", p.display()))
}

/// The text after `=` of `const <name>: <typ> = <value>;` from the first such declaration in `text` (it may run over several lines),
/// without any white space.
fn wert(text: &str, name: &str, wo: &str) -> String {
    let mut zeilen = text.lines();
    while let Some(z) = zeilen.next() {
        let z = z.trim_start();
        let z = z
            .strip_prefix("pub(crate) ")
            .or_else(|| z.strip_prefix("pub "))
            .unwrap_or(z);
        let Some(rest) = z
            .strip_prefix("const ")
            .and_then(|r| r.strip_prefix(name))
            .and_then(|r| r.strip_prefix(':'))
        else {
            continue;
        };
        let (_, anfang) = rest
            .split_once('=')
            .unwrap_or_else(|| panic!("const {name} in {wo} hat kein ="));
        let mut gesamt = anfang.to_owned();
        while !gesamt.trim_end().ends_with(';') {
            let n = zeilen
                .next()
                .unwrap_or_else(|| panic!("const {name} in {wo} endet nicht"));
            gesamt.push_str(n);
        }
        let ohne: String = gesamt.chars().filter(|c| !c.is_whitespace()).collect();
        return ohne
            .strip_suffix(';')
            .expect("ends with ;")
            .replace(",]", "]");
    }
    panic!("const {name} fehlt in {wo}");
}

/// [`wert`] of `name` in the source, with every element of a list that is the bare name of a constant (`FESTE_WERTE` names
/// `OHNE_HOOKS`) replaced by the value of that constant of the same file; a named constant that is missing makes it red.
fn aufgeloest(text: &str, name: &str, wo: &str) -> String {
    let w = wert(text, name, wo);
    let Some(innen) = w.strip_prefix('[').and_then(|r| r.strip_suffix(']')) else {
        return w;
    };
    let name_einer_konstante = |t: &str| {
        t.starts_with(|c: char| c.is_ascii_uppercase())
            && t.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    let teile: Vec<String> = innen
        .split(',')
        .map(|t| {
            if name_einer_konstante(t) {
                wert(text, t, wo)
            } else {
                t.to_owned()
            }
        })
        .collect();
    format!("[{}]", teile.join(","))
}

#[test]
fn die_kopien_der_git_aufrufe_von_lauf_stimmen() {
    let crate_ordner = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ordner = lesen(&crate_ordner.join("../lauf/src/git_ordner.rs"));
    let sys = lesen(&crate_ordner.join("../lauf/src/git_sys.rs"));
    let holen = lesen(&crate_ordner.join("../lauf/src/git_holen.rs"));
    let konfig = lesen(&crate_ordner.join("../lauf/src/konfig.rs"));
    let dienst = lesen(&crate_ordner.join("src/git_feld.rs"));
    let quellen = [
        ("GIT", &sys, "crates/lauf/src/git_sys.rs"),
        ("UMGEBUNG", &sys, "crates/lauf/src/git_sys.rs"),
        ("FESTE_WERTE", &ordner, "crates/lauf/src/git_ordner.rs"),
        ("KONFIG_PFAD", &konfig, "crates/lauf/src/konfig.rs"),
    ];
    for (name, quelle, wo) in quellen {
        let soll = aufgeloest(quelle, name, wo);
        let ist = wert(&dienst, name, "src/git_feld.rs");
        assert_eq!(ist, soll, "{name} ist eine Kopie aus {wo}");
    }
    // the names in the state folder: `AGENTEN` of `git_ordner.rs` and `AUSGABE` of `git_holen.rs`
    assert_eq!(
        wert(&dienst, "EINTRAEGE", "src/git_feld.rs"),
        wert(&ordner, "AGENTEN", "crates/lauf/src/git_ordner.rs"),
        "EINTRAEGE ist eine Kopie von AGENTEN"
    );
    assert_eq!(
        wert(&dienst, "AUSGABE", "src/git_feld.rs"),
        wert(&holen, "AUSGABE", "crates/lauf/src/git_holen.rs"),
        "AUSGABE ist eine Kopie von AUSGABE"
    );
}

/// The reader of the values itself: one line, several lines, a missing constant is red.
#[test]
fn der_leser_der_werte() {
    let text = "pub const A: &str = \"x\";\n    const B: [&str; 2] = [\n        \"a\",\n        \"b\",\n    ];\n";
    assert_eq!(wert(text, "A", "t"), "\"x\"");
    assert_eq!(wert(text, "B", "t"), "[\"a\",\"b\"]");
    assert!(std::panic::catch_unwind(|| wert(text, "C", "t")).is_err());
    assert!(std::panic::catch_unwind(|| wert(text, "AB", "t")).is_err());
    // a list that names another constant of the same file takes its value; a named constant that is missing is red
    let text = "const X: &str = \"x=1\";\nconst L: [&str; 2] = [X, \"y\"];\nconst M: [&str; 1] = [FEHLT];\n";
    assert_eq!(aufgeloest(text, "L", "t"), "[\"x=1\",\"y\"]");
    assert_eq!(aufgeloest(text, "X", "t"), "\"x=1\"");
    assert!(std::panic::catch_unwind(|| aufgeloest(text, "M", "t")).is_err());
}
