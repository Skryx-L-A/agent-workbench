//! The lock of the reading and grading ways (contract, section 12): until the open points named there are closed, no other
//! crate of the workspace uses them. This test reads the sources of all other crates and fails when one names more of this crate
//! than the three allowed ways: `bewertung`, `dokument::generiert_kennzeichen` and `form::ueberschriftenpfad`. What is not
//! allowed is locked, so a type that the root of the crate exports again, a glob and an alias of the crate count as well.

use std::fs;
use std::path::{Path, PathBuf};

const CRATE: &str = "wissensquellen";

/// The words and the single other characters of a source, without the lines that are only a comment.
fn marken(quelle: &str) -> Vec<String> {
    let mut aus = Vec::new();
    for zeile in quelle.lines().filter(|z| !z.trim_start().starts_with("//")) {
        let mut wort = String::new();
        for c in zeile.chars() {
            if c.is_alphanumeric() || c == '_' {
                wort.push(c);
                continue;
            }
            if !wort.is_empty() {
                aus.push(std::mem::take(&mut wort));
            }
            if !c.is_whitespace() {
                aus.push(c.to_string());
            }
        }
        if !wort.is_empty() {
            aus.push(wort);
        }
    }
    aus
}

/// The marks behind `::`, if the marks start with it.
fn weiter(m: &[String]) -> Option<&[String]> {
    match m {
        [a, b, rest @ ..] if a == ":" && b == ":" => Some(rest),
        _ => None,
    }
}

/// The items of a group `{a, b::{c, d}}` whose opening brace is the first mark.
fn gruppe(m: &[String]) -> Vec<&[String]> {
    let mut aus = Vec::new();
    let (mut tiefe, mut start) = (0, 1);
    for (i, t) in m.iter().enumerate() {
        match t.as_str() {
            "{" => tiefe += 1,
            "}" => tiefe -= 1,
            _ => {}
        }
        if tiefe == 0 || (tiefe == 1 && t == ",") {
            aus.push(&m[start..i]);
            start = i + 1;
        }
        if tiefe == 0 {
            break;
        }
    }
    aus.retain(|g| !g.is_empty());
    aus
}

/// Whether a path below `oben` names only allowed ways.
fn erlaubt(oben: &str, m: &[String]) -> bool {
    match m.first().map(String::as_str) {
        Some("{") => gruppe(m).into_iter().all(|g| erlaubt(oben, g)),
        Some("bewertung") => oben.is_empty(),
        Some(modul @ ("dokument" | "form")) if oben.is_empty() => {
            weiter(&m[1..]).is_some_and(|rest| erlaubt(modul, rest))
        }
        Some("generiert_kennzeichen") => oben == "dokument",
        Some("ueberschriftenpfad") => oben == "form",
        _ => false,
    }
}

/// Whether a source uses a locked way.
fn verstoss(quelle: &str) -> bool {
    let m = marken(quelle);
    m.iter()
        .enumerate()
        .filter(|(_, t)| *t == CRATE)
        .any(|(i, _)| {
            let rest = &m[i + 1..];
            let davor = i.checked_sub(1).map(|j| m[j].as_str());
            match weiter(rest) {
                Some(pfad) => !erlaubt("", pfad),
                None => rest.first().is_some_and(|t| t == "as") || davor == Some("crate"),
            }
        })
}

fn quelldateien(ordner: &Path, aus: &mut Vec<PathBuf>) {
    for e in fs::read_dir(ordner).expect("a folder") {
        let e = e.expect("an entry");
        let art = e.file_type().expect("a kind");
        let name = e.file_name();
        if art.is_dir() && name != "target" {
            quelldateien(&e.path(), aus);
        } else if art.is_file()
            && (e.path().extension().is_some_and(|x| x == "rs") || name == "Cargo.toml")
        {
            aus.push(e.path());
        }
    }
}

#[test]
fn kein_anderes_crate_nutzt_die_gesperrten_wege() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut dateien = Vec::new();
    for e in fs::read_dir(&crates).expect("the crates") {
        let e = e.expect("an entry");
        if e.file_type().expect("a kind").is_dir() && e.file_name() != CRATE {
            quelldateien(&e.path(), &mut dateien);
        }
    }
    assert!(dateien.len() > 100, "the other crates are not found");
    let schuldig: Vec<String> = dateien
        .iter()
        .filter(|p| {
            let text = String::from_utf8_lossy(&fs::read(p).expect("a file")).into_owned();
            if p.extension().is_some_and(|x| x == "toml") {
                // Another name for the crate would hide its use from this test.
                text.replace(' ', "")
                    .contains(&format!("package=\"{CRATE}\""))
            } else {
                verstoss(&text)
            }
        })
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        schuldig.is_empty(),
        "locked ways of {CRATE} are used (contract, section 12): {schuldig:?}"
    );
}

#[test]
fn die_pruefung_erkennt_jede_schreibweise() {
    for modul in [
        "quellen",
        "vault",
        "git",
        "git_repo",
        "wiki",
        "einstufen",
        "untergrenze",
        "treffer",
    ] {
        assert!(verstoss(&format!("use wissensquellen::{modul};")));
        assert!(verstoss(&format!("let x = wissensquellen::{modul}::f();")));
        assert!(verstoss(&format!(
            "use wissensquellen::{{\n    bewertung::lesen,\n    {modul}::X,\n}};"
        )));
    }
    for quelle in [
        "use wissensquellen as w;",
        "use ::wissensquellen as w;",
        "extern crate wissensquellen;",
        "use wissensquellen::*;",
        "use wissensquellen::Quellendatei;",
        "use wissensquellen::form::{ueberschriftenpfad, url_form};",
        "use wissensquellen::dokument;",
        "use wissensquellen::form::*;",
    ] {
        assert!(verstoss(quelle), "{quelle}");
    }
    for quelle in [
        "use wissensquellen::bewertung::{A, B};",
        "use wissensquellen::dokument::generiert_kennzeichen;",
        "let b = wissensquellen::form::ueberschriftenpfad(t, 0);",
        "use wissensquellen::{bewertung::A, form::ueberschriftenpfad, dokument::{generiert_kennzeichen}};",
        "/// see wissensquellen::vault",
        "let p = \"spec/wissensquellen/faelle\";",
    ] {
        assert!(!verstoss(quelle), "{quelle}");
    }
}
