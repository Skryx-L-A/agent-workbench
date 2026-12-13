//! Every shipped program takes the first step of the search for libraries under Windows (contract `dienst`, section 21e).
//!
//! The lists `paket/ubuntu-26.04-x64/lieferumfang.txt` and `paket/windows-x64/lieferumfang.txt` name the shipped programs as
//! `bin:<crate>:<programm>`; the test checks every program of both, each once. For each of them
//! the test finds the file of its `main`: the `[[bin]]` entry of that name in the `Cargo.toml` of the crate, else `src/main.rs`
//! of the package of that name, else `src/bin/<programm>.rs`. The first statement of every `main` that is active under Windows
//! must be `#[cfg(windows)]` followed by `if let Some(code) = dllsuche::haerten("<programm>") {`. The two programs with their own
//! function, `wb-dienst` (`programm` in `dienst/src/lib.rs`), `wb-bruecke` (`lauf` in `bruecke/src/programm.rs`) and
//! `werkbank-stelle` (`programm` in `stelle/src/sys/windows.rs`, a file built under Windows only, so without `#[cfg(windows)]`),
//! must start with their fixed form. A program in [`BEKANNTE_LUECKEN`] is red today and named there with its reason; a test
//! demands that it is still red, so the entry goes when the gap is closed.
//!
//! A program whose `build.rs` loads libraries delayed (`dllsuche::bau::verzoegert`) must start with the first step too, with no
//! exception of [`BEKANNTE_LUECKEN`]: the delayed libraries come after it, and their own imports from `System32` only.
//!
//! The test reads files only: it builds nothing and starts no process. The counter-probes change copies in memory or in one
//! throwaway folder, never the real files.

use std::fs;
use std::path::{Path, PathBuf};

const LIEFERUMFAENGE: [&str; 2] = [
    "paket/ubuntu-26.04-x64/lieferumfang.txt",
    "paket/windows-x64/lieferumfang.txt",
];
const CFG_WINDOWS: &str = "#[cfg(windows)]";

/// The fixed first statements of a program with its own function: what the function must start with.
type Anfang = &'static [&'static str];

/// A program with its own function instead of `main`: program name, crate, file in the crate, function head, fixed first
/// statements.
const EIGENE_FUNKTION: [(&str, &str, &str, &str, Anfang); 3] = [
    (
        "wb-dienst",
        "dienst",
        "src/lib.rs",
        "pub fn programm(",
        &[
            CFG_WINDOWS,
            "if let Some(code) = sys::dll_suche_haerten() {",
        ],
    ),
    (
        "wb-bruecke",
        "bruecke",
        "src/programm.rs",
        "pub fn lauf(",
        &[
            CFG_WINDOWS,
            "if let Some(code) = crate::sys::dll_suche_haerten(fehler) {",
        ],
    ),
    (
        "werkbank-stelle",
        "stelle",
        "src/sys/windows.rs",
        "pub fn programm(",
        &["if let Some(code) = dllsuche::haerten(\"werkbank-stelle\") {"],
    ),
];

/// Bekannte Luecke, Behebung in der Spur des Crates; keine neue Ausnahme ohne Entscheid des Orchestrators.
///
/// Shipped programs of the Windows list without the first step on every way of their start, by exact name, with the reason.
/// The list is closed: exactly these names, no pattern. They are red; [`bekannte_luecken_sind_noch_rot`] demands it, so an
/// entry goes when its gap is closed. Every other program without the first step stays red.
const BEKANNTE_LUECKEN: [(&str, &str); 0] = [];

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

/// The programs of the list whose source is `bin:<crate>:<programm>`, each once.
fn ausgelieferte(liste: &str) -> Vec<Programm> {
    let mut programme: Vec<Programm> = Vec::new();
    for p in liste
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
    {
        if !programme.contains(&p) {
            programme.push(p);
        }
    }
    programme
}

/// Both lists, one after the other.
fn lieferumfaenge(rust: &Path) -> String {
    LIEFERUMFAENGE
        .iter()
        .map(|l| lese_datei(&rust.join(l)))
        .collect::<Vec<_>>()
        .join("\n")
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

/// The first `anzahl` statements of the body of the function whose head is line `i`. Blank lines, comments and `use` lines are
/// skipped.
fn erste_anweisungen(zeilen: &[&str], i: usize, anzahl: usize) -> Vec<String> {
    let Some(kopf_ende) = (i..zeilen.len()).find(|&j| zeilen[j].trim_end().ends_with('{')) else {
        return Vec::new();
    };
    zeilen[kopf_ende + 1..]
        .iter()
        .map(|z| z.trim())
        .filter(|z| !z.is_empty() && !z.starts_with("//") && !z.starts_with("use "))
        .take(anzahl)
        .map(str::to_string)
        .collect()
}

/// Every function with the head `kopf` that is active under Windows must start with the statements `erwartet`.
fn pruefe_quelltext(text: &str, kopf: &str, erwartet: &[&str]) -> Result<(), String> {
    let zeilen: Vec<&str> = text.lines().collect();
    let mut gefunden = 0;
    for i in 0..zeilen.len() {
        if !zeilen[i].trim_start().starts_with(kopf) || !unter_windows_aktiv(&zeilen, i) {
            continue;
        }
        gefunden += 1;
        let anfang = erste_anweisungen(&zeilen, i, erwartet.len());
        if anfang != erwartet {
            let gefunden = if anfang.is_empty() {
                "(keine)".to_string()
            } else {
                anfang.join(" | ")
            };
            return Err(format!(
                "erste Anweisung unter Windows: {gefunden}, erwartet: {}",
                erwartet.join(" | ")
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
    pruefe_quelltext(&text, "fn main(", &[CFG_WINDOWS, &erwartet])
        .map_err(|g| format!("crate {}: {g}", p.krate))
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

/// The red lines without those of [`BEKANNTE_LUECKEN`], matched by the exact program name before `: `.
fn ohne_bekannte_luecken(rot: Vec<String>) -> Vec<String> {
    rot.into_iter()
        .filter(|z| {
            !BEKANNTE_LUECKEN
                .iter()
                .any(|(n, _)| z.split_once(": ").map(|(name, _)| name) == Some(*n))
        })
        .collect()
}

#[test]
fn ausgelieferte_programme_haerten_die_dll_suche_zuerst() {
    let rust = rust_wurzel();
    let liste = lieferumfaenge(&rust);
    let crates = rust.join("crates");
    let dir = |k: &str| crates.join(k);
    let rot = ohne_bekannte_luecken(pruefe_liste(&liste, &dir));
    assert!(
        rot.is_empty(),
        "ausgelieferte Programme ohne ersten Schritt DLL-Suche:\n{}",
        rot.join("\n")
    );
}

#[test]
fn gegenprobe_neues_programm_ohne_schutz_ist_rot() {
    let rust = rust_wurzel();
    let mut kopie = lieferumfaenge(&rust);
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
    let Err(rot) = pruefe_quelltext(&kopie, "fn main(", &[CFG_WINDOWS, erwartet]) else {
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
    let Err(rot) = pruefe_quelltext(&falsch, "fn main(", &[CFG_WINDOWS, erwartet]) else {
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
    assert_eq!(
        pruefe_quelltext(richtig, "fn main(", &[CFG_WINDOWS, erwartet]),
        Ok(())
    );
    // counter-case: the main for Unix and Windows without the first step is red
    let ohne = richtig.replacen(
        "    #[cfg(windows)]\n",
        "    let _vorab = 1;\n    #[cfg(windows)]\n",
        1,
    );
    let Err(rot) = pruefe_quelltext(&ohne, "fn main(", &[CFG_WINDOWS, erwartet]) else {
        panic!("Gegenprobe: main fuer Unix und Windows ohne ersten Schritt nicht rot");
    };
    assert!(rot.contains("let _vorab = 1;"), "{rot}");
    // counter-case: any other cfg in front of a main counts as active
    let andere = richtig.replacen(
        "#[cfg(not(any(unix, windows)))]",
        "#[cfg(not(any(unix, target_os = \"none\")))]",
        1,
    );
    assert!(pruefe_quelltext(&andere, "fn main(", &[CFG_WINDOWS, erwartet]).is_err());
}

/// Both lists are read: a program of the Windows list only (the window) and one of the Ubuntu list only are checked.
#[test]
fn beide_listen_werden_geprueft() {
    let programme = ausgelieferte(&lieferumfaenge(&rust_wurzel()));
    let namen: Vec<&str> = programme.iter().map(|p| p.name.as_str()).collect();
    for name in ["werkbank-fenster", "werkbank-stelle", "werkbank-lauf-kind"] {
        assert!(namen.contains(&name), "{name} fehlt: {namen:?}");
    }
    let mut einmal = namen.clone();
    einmal.sort_unstable();
    einmal.dedup();
    assert_eq!(einmal.len(), namen.len(), "ein Programm doppelt: {namen:?}");
}

/// Every known gap is still red; when one is closed, its entry in [`BEKANNTE_LUECKEN`] goes.
#[test]
fn bekannte_luecken_sind_noch_rot() {
    let rust = rust_wurzel();
    let crates = rust.join("crates");
    let dir = |k: &str| crates.join(k);
    let rot = pruefe_liste(&lieferumfaenge(&rust), &dir);
    for (name, grund) in BEKANNTE_LUECKEN {
        assert!(
            rot.iter().any(|z| z.starts_with(&format!("{name}: "))),
            "{name} ist nicht mehr rot ({grund}): den Eintrag in BEKANNTE_LUECKEN entfernen"
        );
    }
}

/// Counter-probe for the Windows list: the window without the first step, in a throwaway copy of its crate, is red.
#[test]
fn gegenprobe_programm_der_windows_liste_ohne_schutz_ist_rot() {
    let rust = rust_wurzel();
    let liste = lese_datei(&rust.join(LIEFERUMFAENGE[1]));
    let echt = rust.join("crates").join("fenster");
    let main_rs = lese_datei(&echt.join("src").join("main.rs"));
    let vorab =
        "    #[cfg(windows)]\n    if let Some(code) = dllsuche::haerten(\"werkbank-fenster\") {";
    assert!(
        main_rs.contains(vorab),
        "Vorlage in fenster/src/main.rs fehlt"
    );
    let ohne = main_rs.replacen(
        vorab,
        "    #[cfg(any())]\n    if let Some(code) = None::<u8> {",
        1,
    );
    let wegwerf = std::env::temp_dir().join(format!(
        "dllsuche-gegenprobe-fenster-{}",
        std::process::id()
    ));
    let kopie = wegwerf.join("fenster");
    fs::create_dir_all(kopie.join("src")).expect("Wegwerfordner anlegen");
    fs::write(
        kopie.join("Cargo.toml"),
        lese_datei(&echt.join("Cargo.toml")),
    )
    .expect("Wegwerf-Cargo.toml schreiben");
    fs::write(kopie.join("src").join("main.rs"), ohne).expect("Wegwerf-main schreiben");
    let crates = rust.join("crates");
    let dir = |k: &str| {
        if k == "fenster" {
            kopie.clone()
        } else {
            crates.join(k)
        }
    };
    let rot = ohne_bekannte_luecken(pruefe_liste(&liste, &dir));
    let _ = fs::remove_dir_all(&wegwerf);
    assert!(
        rot.iter().any(|z| z.starts_with("werkbank-fenster: ")),
        "Gegenprobe: werkbank-fenster ohne Aufruf nicht rot; Ergebnis: {rot:?}"
    );
}

/// The list of known gaps is closed: only the exact names pass, a name that starts like one stays red.
#[test]
fn gegenprobe_bekannte_luecken_nur_mit_genauem_namen() {
    let rot = vec![
        "wb-helfer: crate plattform-helfer: x".to_string(),
        "wb-helfer-neu: crate neu: x".to_string(),
        "wb-plattform2: crate neu: x".to_string(),
        "werkbank-fenster: crate fenster: x".to_string(),
    ];
    assert_eq!(
        ohne_bekannte_luecken(rot),
        vec![
            "wb-helfer: crate plattform-helfer: x".to_string(),
            "wb-helfer-neu: crate neu: x".to_string(),
            "wb-plattform2: crate neu: x".to_string(),
            "werkbank-fenster: crate fenster: x".to_string(),
        ]
    );
}

/// The programs whose `build.rs` loads libraries delayed (`dllsuche::bau::verzoegert`), from the texts `(crate, build.rs)`,
/// and one red line for each that does not start with the first step under Windows, or whose call cannot be read. No program
/// of [`BEKANNTE_LUECKEN`] is spared: a delayed library loads before the first step otherwise.
fn pruefe_verzoegerte(
    build_skripte: &[(String, String)],
    crate_dir: &dyn Fn(&str) -> PathBuf,
) -> (Vec<String>, Vec<String>) {
    let (mut namen, mut rot) = (Vec::new(), Vec::new());
    for (krate, text) in build_skripte {
        match dllsuche::bau::aufrufe_lesen(text) {
            Err(g) => rot.push(format!("crate {krate}: build.rs: {g}")),
            Ok(aufrufe) => {
                for (name, _) in aufrufe {
                    let p = Programm {
                        krate: krate.clone(),
                        name: name.clone(),
                    };
                    if let Err(g) = pruefe_programm(&p, crate_dir) {
                        rot.push(format!("{name}: verzoegerte DLLs ohne ersten Schritt: {g}"));
                    }
                    namen.push(name);
                }
            }
        }
    }
    (namen, rot)
}

/// Every `build.rs` of the crates, as `(crate, text)`.
fn build_skripte(crates: &Path) -> Vec<(String, String)> {
    let mut aus: Vec<(String, String)> = fs::read_dir(crates)
        .unwrap_or_else(|e| panic!("{}: {e}", crates.display()))
        .flatten()
        .filter_map(|e| {
            let text = fs::read_to_string(e.path().join("build.rs")).ok()?;
            Some((e.file_name().to_string_lossy().into_owned(), text))
        })
        .collect();
    aus.sort();
    aus
}

#[test]
fn programme_mit_verzoegerten_dlls_haerten_zuerst() {
    let crates = rust_wurzel().join("crates");
    let dir = |k: &str| crates.join(k);
    let (namen, rot) = pruefe_verzoegerte(&build_skripte(&crates), &dir);
    assert!(
        namen.iter().any(|n| n == "werkbank-fenster"),
        "kein build.rs mit dllsuche::bau::verzoegert fuer werkbank-fenster gefunden: {namen:?}"
    );
    assert!(
        rot.is_empty(),
        "verzoegerte DLLs ohne ersten Schritt DLL-Suche:\n{}",
        rot.join("\n")
    );
}

/// Counter-probe: the window with its real `build.rs`, its `main` without the first step in a throwaway copy, is red; so is a
/// `build.rs` whose call cannot be read.
#[test]
fn gegenprobe_verzoegert_ohne_ersten_schritt_ist_rot() {
    let rust = rust_wurzel();
    let echt = rust.join("crates").join("fenster");
    let build_rs = lese_datei(&echt.join("build.rs"));
    let main_rs = lese_datei(&echt.join("src").join("main.rs"));
    let vorab =
        "    #[cfg(windows)]\n    if let Some(code) = dllsuche::haerten(\"werkbank-fenster\") {";
    assert!(
        main_rs.contains(vorab),
        "Vorlage in fenster/src/main.rs fehlt"
    );
    let ohne = main_rs.replacen(vorab, &format!("    let _vorab = 1;\n{vorab}"), 1);
    let wegwerf = std::env::temp_dir().join(format!(
        "dllsuche-gegenprobe-verzoegert-{}",
        std::process::id()
    ));
    let kopie = wegwerf.join("fenster");
    fs::create_dir_all(kopie.join("src")).expect("Wegwerfordner anlegen");
    fs::write(
        kopie.join("Cargo.toml"),
        lese_datei(&echt.join("Cargo.toml")),
    )
    .expect("Wegwerf-Cargo.toml schreiben");
    fs::write(kopie.join("src").join("main.rs"), ohne).expect("Wegwerf-main schreiben");
    let dir = |_: &str| kopie.clone();
    let skripte = [("fenster".to_owned(), build_rs)];
    let (namen, rot) = pruefe_verzoegerte(&skripte, &dir);
    let _ = fs::remove_dir_all(&wegwerf);
    assert_eq!(namen, ["werkbank-fenster"]);
    assert!(
        rot.len() == 1
            && rot[0].starts_with("werkbank-fenster: verzoegerte DLLs ohne ersten Schritt: ")
            && rot[0].contains("let _vorab = 1;"),
        "Gegenprobe: verzoegert ohne ersten Schritt nicht rot: {rot:?}"
    );
    // a call the test cannot read is red, never no call
    let unlesbar = [(
        "fenster".to_owned(),
        "fn main() {\n    dllsuche::bau::verzoegert(NAME, &DLLS);\n}\n".to_owned(),
    )];
    let (namen, rot) = pruefe_verzoegerte(&unlesbar, &|k: &str| rust.join("crates").join(k));
    assert!(
        namen.is_empty(),
        "Gegenprobe: unlesbarer Aufruf liefert Programme: {namen:?}"
    );
    assert!(
        rot.len() == 1 && rot[0].starts_with("crate fenster: build.rs: "),
        "Gegenprobe: unlesbarer Aufruf nicht rot: {rot:?}"
    );
}
