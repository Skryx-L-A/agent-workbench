//! The place of `lauf.json` under Windows (contract `dienst`, Nachtrag 10.12.2026 point 3): the service reads it as `lauf` does, but
//! this crate does not depend on `lauf`, so `src/sys/windows.rs` holds copies of four constants of `crates/lauf/src/konfig_form.rs`.
//! This test binds the copies to the source on every system: it reads both files at run time (no `include_str!`, which the export
//! chain cannot follow) and compares the values. A missing file or constant makes it red; nothing is skipped.

use std::fs;
use std::path::Path;

/// The value of the literal `lit` (`r"..."`, `"..."` or a number with `_`) as text.
fn wert(lit: &str) -> String {
    let lit = lit.trim();
    if let Some(innen) = lit.strip_prefix("r\"").and_then(|r| r.strip_suffix('"')) {
        innen.to_owned()
    } else if let Some(innen) = lit.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        innen.replace("\\\\", "\\")
    } else {
        lit.replace('_', "")
    }
}

/// The value of `const <name>: <typ> = <literal>;` in `text`, from the first such line.
fn konstante(text: &str, name: &str, wo: &str) -> String {
    text.lines()
        .find_map(|z| {
            let z = z.trim_start();
            let z = z
                .strip_prefix("pub ")
                .or_else(|| z.strip_prefix("pub(super) "))
                .unwrap_or(z);
            let rest = z
                .strip_prefix("const ")?
                .strip_prefix(name)?
                .strip_prefix(':')?;
            let (_, lit) = rest.split_once(" = ")?;
            Some(wert(lit.strip_suffix(';')?))
        })
        .unwrap_or_else(|| panic!("const {name} fehlt in {wo}"))
}

fn lesen(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{} nicht lesbar: {e}", p.display()))
}

#[test]
fn die_kopien_der_orte_von_lauf_stimmen() {
    let crate_ordner = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lauf = lesen(&crate_ordner.join("../lauf/src/konfig_form.rs"));
    let dienst = lesen(&crate_ordner.join("src/sys/windows.rs"));
    // the copies stand in the module `gespraeche` of `windows.rs`, from its constant F1 on (another `DATEI` may stand above)
    let ab = dienst
        .find("pub(super) const F1: &str")
        .expect("das Modul gespraeche in src/sys/windows.rs");
    let dienst = &dienst[ab..];
    for (quelle, kopie) in [
        ("EBENE_WINDOWS", "EBENE"),
        ("ORDNER_WINDOWS", "PERSONEN"),
        ("KONFIG_NAME", "DATEI"),
        ("KONFIG_MAX", "LAUFKONFIG_MAX"),
    ] {
        let soll = konstante(&lauf, quelle, "crates/lauf/src/konfig_form.rs");
        let ist = konstante(dienst, kopie, "src/sys/windows.rs");
        assert_eq!(ist, soll, "{kopie} ist eine Kopie von {quelle}");
    }
    // the parts fit together: the folder of the persons lies below the level
    assert_eq!(
        konstante(dienst, "PERSONEN", "src/sys/windows.rs"),
        format!("{}\\lauf", konstante(dienst, "EBENE", "src/sys/windows.rs"))
    );
}

/// The reader of the literals itself: each form, and a missing constant is red.
#[test]
fn der_leser_der_literale() {
    assert_eq!(wert(r#"r"a\b""#), r"a\b");
    assert_eq!(wert(r#""a\\b""#), r"a\b");
    assert_eq!(wert("65_536"), "65536");
    let text = "pub const A: &str = \"x\";\n    pub(super) const B: u64 = 1_0;\n    const C: &str = r\"y\\z\";\n";
    assert_eq!(konstante(text, "A", "t"), "x");
    assert_eq!(konstante(text, "B", "t"), "10");
    assert_eq!(konstante(text, "C", "t"), r"y\z");
    assert!(std::panic::catch_unwind(|| konstante(text, "D", "t")).is_err());
    assert!(std::panic::catch_unwind(|| konstante(text, "AB", "t")).is_err());
}
