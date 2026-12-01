//! Every shipped program takes the first step of the search for libraries under Windows (contract `dienst`, section 21e).
//!
//! The list `paket/ubuntu-26.04-x64/lieferumfang.txt` names the shipped programs as `bin:<crate>:<programm>`. For each of them
//! the test finds the file of its `main`: the `[[bin]]` entry of that name in the `Cargo.toml` of the crate, else `src/main.rs`
//! of the package of that name, else `src/bin/<programm>.rs`. The first statement of every `main` that is active under Windows
//! must be `#[cfg(windows)]` followed by `if let Some(code) = dllsuche::haerten("<programm>") {`. The two programs with their own
//! function, `wb-dienst` (`programm` in `dienst/src/lib.rs`) and `wb-bruecke` (`lauf` in `bruecke/src/programm.rs`), must start
//! with their fixed form.
//!
//! The test reads files only: it builds nothing and starts no process. The counter-probes change copies in memory or in one
//! throwaway folder, never the real files.

use std::fs;
use std::path::{Path, PathBuf};

const LIEFERUMFANG: &str = "paket/ubuntu-26.04-x64/lieferumfang.txt";
const CFG_WINDOWS: &str = "#[cfg(windows)]";

/// A program with its own function instead of `main`: program name, crate, file in the crate, function head, fixed first form.
const EIGENE_FUNKTION: [(&str, &str, &str, &str, &str); 2] = [
    (
        "wb-dienst",
        "dienst",
        "src/lib.rs",
        "pub fn programm(",
        "if let Some(code) = sys::dll_suche_haerten() {",
    ),
    (
        "wb-bruecke",
        "bruecke",
        "src/programm.rs",
        "pub fn lauf(",
        "if let Some(code) = crate::sys::dll_suche_haerten(fehler) {",
    ),
];

/// One shipped program: the crate and the program name from the source `bin:<crate>:<programm>`.
#[derive(Debug, PartialEq, Eq)]
struct Programm {
    krate: String,
    name: String,
}

fn lese_datei(pfad: &Path) -> String {
    fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

fn rust_wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The programs of the list whose source is `bin:<crate>:<programm>`.
fn ausgelieferte(liste: &str) -> Vec<Programm> {
    liste
        .lines()
        .filter(|z| !z.starts_with('#'))
        .filter_map(|z| z.split_whitespace().nth(2))
        .filter_map(|quelle| quelle.strip_prefix("bin:"))
        .filter_map(|rest| {
            let mut teile = rest.split(':');
            Some(Programm {
                krate: teile.next()?.to_string(),
                name: teile.next()?.to_string(),
            })
        })
        .collect()
}

/// The attributes that switch a function off under Windows, exactly in this form. Any other `cfg` counts as active (the
/// check then looks at the function, the strict side).
const AUS_UNTER_WINDOWS: [&str; 4] = [
    "#[cfg(unix)]",
    "#[cfg(not(windows))]",
    "#[cfg(not(any(unix, windows)))]",
    "#[cfg(not(any(windows, unix)))]",
];

/// A function is active under Windows unless an attribute above it is one of [`AUS_UNTER_WINDOWS`].
fn unter_windows_aktiv(zeilen: &[&str], i: usize) -> bool {
    let mut j = i;
    while j > 0 {
        j -= 1;
        let z = zeilen[j].trim();
        if z.starts_with("///") || z.starts_with("//") {
            continue;
        }
        if !z.starts_with("#[") {
            break;
        }
        if AUS_UNTER_WINDOWS.contains(&z) {
            return false;
        }
    }
    true
}

/// The first two statements of the body of the function whose head is line `i`. Blank lines, comments and `use` lines are skipped.
fn erste_anweisungen(zeilen: &[&str], i: usize) -> Vec<String> {
    let Some(kopf_ende) = (i..zeilen.len()).find(|&j| zeilen[j].trim_end().ends_with('{')) else {
        return Vec::new();
    };
    zeilen[kopf_ende + 1..]
        .iter()
        .map(|z| z.trim())
        .filter(|z| !z.is_empty() && !z.starts_with("//") && !z.starts_with("use "))
        .take(2)
        .map(str::to_string)
        .collect()
}

/// Every function with the head `kopf` that is active under Windows must start with `#[cfg(windows)]` and the line `erwartet`.
fn pruefe_quelltext(text: &str, kopf: &str, erwartet: &str) -> Result<(), String> {
    let zeilen: Vec<&str> = text.lines().collect();
    let mut gefunden = 0;
    for i in 0..zeilen.len() {
        if !zeilen[i].trim_start().starts_with(kopf) || !unter_windows_aktiv(&zeilen, i) {
            continue;
        }
        gefunden += 1;
        let anfang = erste_anweisungen(&zeilen, i);
        let richtig = anfang.first().map(String::as_str) == Some(CFG_WINDOWS)
            && anfang.get(1).map(String::as_str) == Some(erwartet);
        if !richtig {
            let gefunden = if anfang.is_empty() {
                "(keine)".to_string()
            } else {
                anfang.join(" | ")
            };
            return Err(format!(
                "erste Anweisung unter Windows: {gefunden}, erwartet: {CFG_WINDOWS} | {erwartet}"
            ));
        }
    }
    if gefunden == 0 {
        return Err(format!("keine Funktion `{kopf}` unter Windows aktiv"));
    }
    Ok(())
}

/// The file of the `main` of the program `name` in the crate directory `dir`.
fn quelldatei(dir: &Path, name: &str) -> Option<PathBuf> {
    let cargo = fs::read_to_string(dir.join("Cargo.toml")).ok()?;
    let mut paket: Option<String> = None;
    let mut bins: Vec<(Option<String>, Option<String>)> = Vec::new();
    let mut abschnitt = String::new();
    for zeile in cargo.lines().map(str::trim) {
        if zeile.starts_with('[') {
            if zeile == "[[bin]]" {
                bins.push((None, None));
            }
            abschnitt = zeile.to_string();
            continue;
        }
        let Some((schluessel, wert)) = zeile.split_once('=') else {
            continue;
        };
        let wert = wert.trim().trim_matches('"').to_string();
        match (abschnitt.as_str(), schluessel.trim()) {
            ("[package]", "name") => paket = Some(wert),
            ("[[bin]]", "name") => {
                if let Some(bin) = bins.last_mut() {
                    bin.0 = Some(wert);
                }
            }
            ("[[bin]]", "path") => {
                if let Some(bin) = bins.last_mut() {
                    bin.1 = Some(wert);
                }
            }
            _ => {}
        }
    }
    if let Some((_, Some(pfad))) = bins.iter().find(|(n, _)| n.as_deref() == Some(name)) {
        return Some(dir.join(pfad));
    }
    let main_rs = dir.join("src").join("main.rs");
    if paket.as_deref() == Some(name) && main_rs.is_file() {
        return Some(main_rs);
    }
    let bin_rs = dir.join("src").join("bin").join(format!("{name}.rs"));
    bin_rs.is_file().then_some(bin_rs)
}

/// The first step under Windows of one shipped program, or the reason why it is missing.
fn pruefe_programm(p: &Programm, crate_dir: &dyn Fn(&str) -> PathBuf) -> Result<(), String> {
    if let Some(&(_, krate, datei, kopf, erwartet)) = EIGENE_FUNKTION.iter().find(|e| e.0 == p.name)
    {
        if p.krate != krate {
            return Err(format!("crate {}: erwartet crate {krate}", p.krate));
        }
        let text = lese_datei(&crate_dir(krate).join(datei));
        return pruefe_quelltext(&text, kopf, erwartet).map_err(|g| format!("crate {krate}: {g}"));
    }
    let Some(pfad) = quelldatei(&crate_dir(&p.krate), &p.name) else {
        return Err(format!("crate {}: keine Quelldatei der main", p.krate));
    };
    let text = lese_datei(&pfad);
    let erwartet = format!("if let Some(code) = dllsuche::haerten(\"{}\") {{", p.name);
    pruefe_quelltext(&text, "fn main(", &erwartet).map_err(|g| format!("crate {}: {g}", p.krate))
}

/// One line per red shipped program, the program's name first. Empty when every program takes the first step.
fn pruefe_liste(liste: &str, crate_dir: &dyn Fn(&str) -> PathBuf) -> Vec<String> {
    let programme = ausgelieferte(liste);
    if programme.is_empty() {
        return vec!["keine ausgelieferten Programme in der Liste".to_string()];
    }
    programme
        .iter()
        .filter_map(|p| {
            pruefe_programm(p, crate_dir)
                .err()
                .map(|g| format!("{}: {g}", p.name))
        })
        .collect()
}

#[test]
fn ausgelieferte_programme_haerten_die_dll_suche_zuerst() {
    let rust = rust_wurzel();
    let liste = lese_datei(&rust.join(LIEFERUMFANG));
    let crates = rust.join("crates");
    let dir = |k: &str| crates.join(k);
    let rot = pruefe_liste(&liste, &dir);
    assert!(
        rot.is_empty(),
        "ausgelieferte Programme ohne ersten Schritt DLL-Suche:\n{}",
        rot.join("\n")
    );
}

#[test]
fn gegenprobe_neues_programm_ohne_schutz_ist_rot() {
    let rust = rust_wurzel();
    let mut kopie = lese_datei(&rust.join(LIEFERUMFANG));
    kopie.push_str("programm usr/lib/werkbank/neues-programm bin:neues:neues-programm\n");
    let wegwerf =
        std::env::temp_dir().join(format!("dllsuche-gegenprobe-neu-{}", std::process::id()));
    let neu = wegwerf.join("crates").join("neues");
    fs::create_dir_all(neu.join("src")).expect("Wegwerfordner anlegen");
    fs::write(
        neu.join("Cargo.toml"),
        "[package]\nname = \"neues\"\n\n[[bin]]\nname = \"neues-programm\"\npath = \"src/main.rs\"\n",
    )
    .expect("Wegwerf-Cargo.toml schreiben");
    fs::write(
        neu.join("src").join("main.rs"),
        "fn main() {\n    let _ = 1;\n}\n",
    )
    .expect("Wegwerf-main schreiben");
    let crates = rust.join("crates");
    let dir = |k: &str| {
        if k == "neues" {
            wegwerf.join("crates").join(k)
        } else {
            crates.join(k)
        }
    };
    let rot = pruefe_liste(&kopie, &dir);
    let _ = fs::remove_dir_all(&wegwerf);
    assert!(
        rot.iter().any(|z| z.starts_with("neues-programm: ")),
        "Gegenprobe: neues Programm ohne Aufruf nicht rot; Ergebnis: {rot:?}"
    );
}

#[test]
fn gegenprobe_aufruf_nicht_zuerst_ist_rot() {
    let rust = rust_wurzel();
    let text = lese_datei(&rust.join("crates/lauf/src/main.rs"));
    let vorab =
        "    #[cfg(windows)]\n    if let Some(code) = dllsuche::haerten(\"werkbank-lauf\") {";
    assert!(text.contains(vorab), "Vorlage in lauf/src/main.rs fehlt");
    let kopie = text.replacen(vorab, &format!("    let _vorab = 1;\n{vorab}"), 1);
    let erwartet = "if let Some(code) = dllsuche::haerten(\"werkbank-lauf\") {";
    let Err(rot) = pruefe_quelltext(&kopie, "fn main(", erwartet) else {
        panic!("Gegenprobe: Aufruf nicht an erster Stelle nicht rot");
    };
    assert!(
        rot.contains("let _vorab = 1;"),
        "Gegenprobe: die rote Zeile fehlt in der Meldung: {rot}"
    );
}

#[test]
fn gegenprobe_falscher_name_ist_rot() {
    let rust = rust_wurzel();
    let text = lese_datei(&rust.join("crates/lauf/src/main.rs"));
    let falsch = text.replacen(
        "dllsuche::haerten(\"werkbank-lauf\")",
        "dllsuche::haerten(\"lauf\")",
        1,
    );
    assert!(falsch != text, "Vorlage in lauf/src/main.rs fehlt");
    let erwartet = "if let Some(code) = dllsuche::haerten(\"werkbank-lauf\") {";
    let Err(rot) = pruefe_quelltext(&falsch, "fn main(", erwartet) else {
        panic!("Gegenprobe: falscher Name nicht rot");
    };
    assert!(
        rot.contains("dllsuche::haerten(\"lauf\")"),
        "Gegenprobe: der falsche Name fehlt in der Meldung: {rot}"
    );
}

#[test]
fn ein_ersatz_main_fuer_andere_systeme_zaehlt_nicht_unter_windows() {
    // the form of an own main for Unix and Windows plus a stand-in for every other system
    let richtig = "#[cfg(any(unix, windows))]\nfn main() {\n    #[cfg(windows)]\n    if let Some(code) = dllsuche::haerten(\"p\") {\n        return;\n    }\n}\n\n#[cfg(not(any(unix, windows)))]\nfn main() {\n    let _ = 2;\n}\n";
    let erwartet = "if let Some(code) = dllsuche::haerten(\"p\") {";
    assert_eq!(pruefe_quelltext(richtig, "fn main(", erwartet), Ok(()));
    // counter-case: the main for Unix and Windows without the first step is red
    let ohne = richtig.replacen(
        "    #[cfg(windows)]\n",
        "    let _vorab = 1;\n    #[cfg(windows)]\n",
        1,
    );
    let Err(rot) = pruefe_quelltext(&ohne, "fn main(", erwartet) else {
        panic!("Gegenprobe: main fuer Unix und Windows ohne ersten Schritt nicht rot");
    };
    assert!(rot.contains("let _vorab = 1;"), "{rot}");
    // counter-case: any other cfg in front of a main counts as active
    let andere = richtig.replacen(
        "#[cfg(not(any(unix, windows)))]",
        "#[cfg(not(any(unix, target_os = \"none\")))]",
        1,
    );
    assert!(pruefe_quelltext(&andere, "fn main(", erwartet).is_err());
}
