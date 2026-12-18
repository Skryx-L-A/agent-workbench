//! No shipped Windows program imports a library statically that the system could take from the folder of the program
//! (contract `rust/spec/windows-einschluss/README.md`, addendum "DLL-Suche im Dienstweg", point 6). The loader resolves the
//! static imports before `main`, so `dllsuche::haerten` does not reach them, and `/DEPENDENTLOADFLAG:0x800` covers only the
//! import table of the program itself, not the imports of an imported library (block D, 12.12.2026: `firewallapi.dll` loaded
//! `fwbase.dll` from the folder of the program).
//!
//! The closed list `rust/spec/windows-einschluss/statische-importe.txt` names every library a program may import: one of the `KnownDLLs`,
//! an API set, `ntdll.dll`, or a library for which the attrappe block showed 0 marks, with the programs it measured. A library
//! without proof stands there as open: the tests show it and are not red for it, like `BEKANNTE_LUECKEN` of the protection test
//! of this crate.
//!
//! - Part (a) reads every `#[link(name = "...")]` of the shipped crates (`bin:<crate>:` of the Windows list) and of their path
//!   dependencies that a Windows build compiles: a module behind a `cfg` that never holds under Windows, a file below it,
//!   a file with such a `#![cfg]`, and a `#[link]` with such a `cfg` beside it do not count; a file that no `mod` loads and a
//!   `cfg` that depends on a feature count (decision of the orchestrator, 17.12.2026). It runs on every system. It does not see the imports of `std` or of foreign crates; the libraries of the
//!   window (`opengl32.dll`, `dwmapi.dll` and others from winit, glutin, accesskit and windows-sys) come into the list from the
//!   measured import table, not from part (a).
//! - Part (b) reads the import tables (normal and delayed) of every shipped `.exe` of the Windows list in the folder
//!   `WB_WINDOWS_BIN`, which points at the stage folder of the delivery build (`bin\` and `lib\` below it). It is
//!   `#[ignore]`: a plain test run lists it as ignored, never as green. It runs as a stage of the delivery build after the
//!   build, with `--ignored` and the variable; red stops the delivery. Without the variable it is red.
//!
//! The counter-probes work on copies in memory, never on the real files. The open entries go to stderr, so a run shows them.
//! Part (b) writes exactly one fixed line `statische_importe|programme=<n>` to stdout (`n` the number of checked `.exe`) after
//! every program of the Windows list was read; the stage of the delivery build reads it, with `-- --ignored --nocapture`. A
//! missing `.exe` is red ("Programme fehlen", with its path) before the line, and `n` 0 is red.
//!
//! Part (b) has one more rule, apart from the list: a library that a `build.rs` delays for a program
//! (`dllsuche::bau::verzoegert`, read with `dllsuche::bau::aufrufe_lesen`) must stand in the table of delayed imports of that
//! program only; in its normal import table it is red. The rule closes no entry of the list: a delayed library stays open
//! until the attrappe block shows its proof.
#![allow(clippy::print_stderr, clippy::print_stdout)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const WINDOWS_LISTE: &str = "paket/windows-x64/lieferumfang.txt";
const IMPORTLISTE: &str = "spec/windows-einschluss/statische-importe.txt";

fn rust_wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn lese(pfad: &Path) -> String {
    fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// One entry of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Eintrag {
    offen: bool,
    dll: String,
    art: String,
    programme: Vec<String>,
}

/// The list: the measured `KnownDLLs` and the entries.
#[derive(Debug, Default)]
struct Liste {
    knowndlls: BTreeSet<String>,
    eintraege: Vec<Eintrag>,
}

/// `Block <name> <TT.MM.JJJJ> marken=0`.
fn blockbeleg(beleg: &str) -> bool {
    let t: Vec<&str> = beleg.split(' ').collect();
    let datum = |d: &str| {
        let s: Vec<&str> = d.split('.').collect();
        s.len() == 3
            && [2, 2, 4]
                .iter()
                .zip(&s)
                .all(|(n, x)| x.len() == *n && x.chars().all(|c| c.is_ascii_digit()))
    };
    t.len() == 4 && t[0] == "Block" && !t[1].is_empty() && datum(t[2]) && t[3] == "marken=0"
}

/// Reads the list and checks its form. Every error names the line. A closed entry needs its proof: `knowndll` only for a name
/// of the line `knowndlls`, `apiset` only for `api-ms-win-*` and `ext-ms-win-*`, `system` only for `ntdll.dll`, `block` only with
/// `Block <name> <date> marken=0` and named programs. `firewallapi.dll` stands nowhere.
fn liste_lesen(text: &str) -> Result<Liste, Vec<String>> {
    let mut l = Liste::default();
    let mut fehler = Vec::new();
    let mut gesehen = BTreeSet::new();
    for (nr, z) in text.lines().enumerate().map(|(i, z)| (i + 1, z.trim())) {
        if z.is_empty() || z.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = z.split('|').collect();
        if f[0] == "knowndlls" && f.len() == 3 {
            l.knowndlls = f[1].split(',').map(str::to_owned).collect();
            continue;
        }
        if f.len() != 5 || !matches!(f[0], "geschlossen" | "offen") {
            fehler.push(format!("Zeile {nr}: Form"));
            continue;
        }
        let (dll, art, programme, beleg) = (f[1], f[2], f[3], f[4]);
        let programme: Vec<String> = programme.split(',').map(str::to_owned).collect();
        let alle = programme == ["*"];
        let ok = match (f[0], art) {
            ("offen", _) => alle && !beleg.is_empty(),
            (_, "knowndll") => alle && l.knowndlls.contains(dll),
            (_, "apiset") => alle && matches!(dll, "api-ms-win-*" | "ext-ms-win-*"),
            (_, "system") => alle && dll == "ntdll.dll",
            (_, "block") => !alle && !programme.iter().any(String::is_empty) && blockbeleg(beleg),
            _ => false,
        };
        if !ok {
            fehler.push(format!("Zeile {nr}: {dll} ohne Beleg fuer {} {art}", f[0]));
        }
        if dll.eq_ignore_ascii_case("firewallapi.dll") {
            fehler.push(format!("Zeile {nr}: firewallapi.dll steht auf der Liste"));
        }
        if !gesehen.insert(dll.to_owned()) {
            fehler.push(format!("Zeile {nr}: {dll} doppelt"));
        }
        l.eintraege.push(Eintrag {
            offen: f[0] == "offen",
            dll: dll.to_owned(),
            art: art.to_owned(),
            programme,
        });
    }
    if l.knowndlls.is_empty() {
        fehler.push("keine Zeile knowndlls".to_owned());
    }
    if fehler.is_empty() {
        Ok(l)
    } else {
        Err(fehler)
    }
}

/// The verdict for one import of one program.
#[derive(Debug, PartialEq, Eq)]
enum Urteil {
    Geschlossen,
    Offen,
    Rot,
}

impl Liste {
    fn urteil(&self, programm: &str, dll: &str) -> Urteil {
        let dll = dll.to_ascii_lowercase();
        let passt = |e: &Eintrag| match e.dll.strip_suffix('*') {
            Some(anfang) => dll.starts_with(anfang),
            None => e.dll == dll,
        };
        match self.eintraege.iter().find(|e| passt(e)) {
            Some(e) if e.offen => Urteil::Offen,
            Some(e) if e.art != "block" || e.programme.iter().any(|p| p == programm) => {
                Urteil::Geschlossen
            }
            _ => Urteil::Rot,
        }
    }
}

/// The verdicts of all imports: the red lines and the open lines, each `<programm>: <dll>`.
fn pruefen(liste: &Liste, importe: &[(String, BTreeSet<String>)]) -> (Vec<String>, Vec<String>) {
    let (mut rot, mut offen) = (Vec::new(), Vec::new());
    for (p, dlls) in importe {
        for d in dlls {
            match liste.urteil(p, d) {
                Urteil::Rot => rot.push(format!("{p}: {d}")),
                Urteil::Offen => offen.push(format!("{p}: {d}")),
                Urteil::Geschlossen => {}
            }
        }
    }
    (rot, offen)
}

/// The shipped programs of the Windows list: path of the `.exe` and source (`bin:<crate>:<name>` or `fremd:...`).
fn programme(liste: &str) -> Vec<(String, String)> {
    liste
        .lines()
        .filter(|z| !z.starts_with('#'))
        .filter_map(|z| {
            let f: Vec<&str> = z.split_whitespace().collect();
            (f.len() >= 3
                && Path::new(f[1])
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("exe")))
            .then(|| (f[1].to_owned(), f[2].to_owned()))
        })
        .collect()
}

/// The name of the program in cargo for a line of the Windows list: `<name>` of `bin:<crate>:<name>`, which `build.rs` names in
/// `dllsuche::bau::verzoegert` (`lib/wb-halter.exe` is `bin:halter:werkbank-halter`); for any other source the file name.
fn bin_name(pfad: &str, quelle: &str) -> String {
    quelle
        .strip_prefix("bin:")
        .and_then(|r| r.split(':').nth(1))
        .map_or_else(|| name(pfad), str::to_owned)
}

/// The libraries each of these programs must load delayed (`dllsuche::bau::verzoegert` in the `build.rs` of its crate). The
/// functions they take from `secur32.dll` are forwarders to `sspicli.dll`, which the loader resolves before `main` with the
/// folder of the program first (attrappe block E2, 12.12.2026: `0xC0000139` with a dummy `sspicli.dll` in each folder).
/// A program of this list without its call is red; part (b) then sees the library in its normal import table.
const PFLICHT_VERZOEGERT: [(&str, &str); 3] = [
    ("modellweg", "secur32.dll"),
    ("werkbank-halter", "secur32.dll"),
    ("werkbank-lauf", "secur32.dll"),
];

/// One red line `<programm>: <dll> nicht verzoegert gebaut` for every entry of [`PFLICHT_VERZOEGERT`] without its call.
fn pflicht_fehlt(aufrufe: &[(String, Vec<String>)]) -> Vec<String> {
    PFLICHT_VERZOEGERT
        .iter()
        .filter(|(p, dll)| {
            !aufrufe
                .iter()
                .any(|(q, dlls)| q == p && dlls.iter().any(|d| d.eq_ignore_ascii_case(dll)))
        })
        .map(|(p, dll)| format!("{p}: {dll} nicht verzoegert gebaut"))
        .collect()
}

/// The program name of a path of the list: the file name without `.exe`.
fn name(pfad: &str) -> String {
    let datei = pfad.rsplit('/').next().unwrap_or(pfad);
    datei.strip_suffix(".exe").unwrap_or(datei).to_owned()
}

// ---- part (a): the source

/// The path dependencies of a crate that a Windows build links: `[dependencies]` and
/// `[target.'cfg(...windows...)'.dependencies]`, never `dev-` or `build-dependencies`.
fn pfad_abhaengigkeiten(cargo_toml: &str) -> Vec<String> {
    let mut aus = Vec::new();
    let mut aktiv = false;
    for z in cargo_toml.lines().map(str::trim) {
        if z.starts_with('[') {
            aktiv = z == "[dependencies]"
                || (z.starts_with("[target.")
                    && z.contains("windows")
                    && z.ends_with(".dependencies]"));
            continue;
        }
        if let (true, Some(i)) = (aktiv, z.find("path = \"../")) {
            let rest = &z[i + "path = \"../".len()..];
            if let Some(ende) = rest.find('"') {
                aus.push(rest[..ende].to_owned());
            }
        }
    }
    aus
}

/// The tokens of a source text without comments: identifiers and numbers, string literals (with their quotes), char
/// literals and single punctuation characters. Enough for attributes and `mod` declarations, not a Rust lexer.
fn zeichen(text: &str) -> Vec<String> {
    let z: Vec<char> = text.chars().collect();
    let mut aus = Vec::new();
    let mut i = 0;
    while i < z.len() {
        let c = z[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && z.get(i + 1) == Some(&'/') {
            while i < z.len() && z[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && z.get(i + 1) == Some(&'*') {
            let mut tiefe = 0usize;
            while i < z.len() {
                if z[i] == '/' && z.get(i + 1) == Some(&'*') {
                    tiefe += 1;
                    i += 2;
                } else if z[i] == '*' && z.get(i + 1) == Some(&'/') {
                    tiefe -= 1;
                    i += 2;
                    if tiefe == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c == '"' {
            let start = i;
            i += 1;
            while i < z.len() && z[i] != '"' {
                i += if z[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
            aus.push(z[start..i.min(z.len())].iter().collect());
        } else if c == '\'' {
            // a char literal ('a', '"', '\n'); otherwise a lifetime, which stays a single character
            let ende = if z.get(i + 1) == Some(&'\\') {
                (i + 2..z.len()).find(|&j| z[j] == '\'')
            } else if z.get(i + 2) == Some(&'\'') {
                Some(i + 2)
            } else {
                None
            };
            let ende = ende.unwrap_or(i);
            aus.push(z[i..=ende].iter().collect());
            i = ende + 1;
        } else if c.is_alphanumeric() || c == '_' {
            let start = i;
            while i < z.len() && (z[i].is_alphanumeric() || z[i] == '_') {
                i += 1;
            }
            let wort: String = z[start..i].iter().collect();
            // a raw string: r"...", r#"..."#, br"..."
            let roh = (wort == "r" || wort == "br") && matches!(z.get(i), Some('"' | '#'));
            if roh {
                let mut zaun = 0;
                while z.get(i) == Some(&'#') {
                    zaun += 1;
                    i += 1;
                }
                if z.get(i) == Some(&'"') {
                    let schluss: String = std::iter::once('"')
                        .chain(std::iter::repeat_n('#', zaun))
                        .collect();
                    let rest: String = z[i + 1..].iter().collect();
                    let laenge = rest
                        .find(&schluss)
                        .map_or(rest.len(), |p| p + schluss.len());
                    let inhalt: String = rest.chars().take(laenge).collect();
                    i += 1 + inhalt.chars().count();
                    aus.push(format!("r\"{inhalt}"));
                    continue;
                }
                aus.push(wort);
                for _ in 0..zaun {
                    aus.push("#".to_owned());
                }
                continue;
            }
            aus.push(wort);
        } else {
            aus.push(c.to_string());
            i += 1;
        }
    }
    aus
}

/// The index after the bracket that closes the one at `t[i]` (`(` or `[`).
fn schliesst(t: &[String], i: usize) -> usize {
    let (auf, zu) = if t[i] == "(" { ("(", ")") } else { ("[", "]") };
    let mut tiefe = 0usize;
    for (j, s) in t.iter().enumerate().skip(i) {
        if s == auf {
            tiefe += 1;
        } else if s == zu {
            tiefe -= 1;
            if tiefe == 0 {
                return j + 1;
            }
        }
    }
    t.len()
}

/// A `cfg` predicate at `t[i..]` for a Windows target, and the index after it: `Some(false)` only if it can never hold
/// under Windows, `Some(true)` if it always holds there, `None` if it depends on something else (a feature, `test`).
fn cfg_unter_windows(t: &[String], i: usize) -> (Option<bool>, usize) {
    let Some(name) = t.get(i) else {
        return (None, i);
    };
    if t.get(i + 1).is_some_and(|s| s == "=") {
        let wert = t.get(i + 2).map_or("", |s| s.trim_matches('"'));
        let urteil = match name.as_str() {
            "target_os" | "target_family" => Some(wert == "windows"),
            "target_vendor" if wert == "apple" => Some(false),
            _ => None,
        };
        return (urteil, i + 3);
    }
    if t.get(i + 1).is_some_and(|s| s == "(") {
        let ende = schliesst(t, i + 1);
        let mut werte = Vec::new();
        let mut j = i + 2;
        while j + 1 < ende {
            let (w, weiter) = cfg_unter_windows(t, j);
            werte.push(w);
            j = weiter;
            if t.get(j).is_some_and(|s| s == ",") {
                j += 1;
            }
        }
        let urteil = match name.as_str() {
            "not" => werte.first().copied().flatten().map(|w| !w),
            "all" if werte.contains(&Some(false)) => Some(false),
            "all" if werte.iter().all(|w| *w == Some(true)) => Some(true),
            "any" if werte.contains(&Some(true)) => Some(true),
            "any" if werte.iter().all(|w| *w == Some(false)) => Some(false),
            _ => None,
        };
        return (urteil, ende);
    }
    let urteil = match name.as_str() {
        "windows" => Some(true),
        "unix" => Some(false),
        _ => None,
    };
    (urteil, i + 1)
}

/// Whether the attribute `t[i..ende]` (the tokens inside `#[` and `]`) is a `cfg` that can never hold under Windows.
fn cfg_nie_windows(t: &[String], i: usize) -> bool {
    t.get(i).is_some_and(|s| s == "cfg")
        && t.get(i + 1).is_some_and(|s| s == "(")
        && cfg_unter_windows(t, i + 2).0 == Some(false)
}

/// The index of the bracket that opens the one at `t[zu]` (`)` or `]`).
fn oeffnet(t: &[String], zu: usize) -> Option<usize> {
    let (auf, schluss) = if t[zu] == ")" { ("(", ")") } else { ("[", "]") };
    let mut tiefe = 0usize;
    for k in (0..=zu).rev() {
        if t[k] == schluss {
            tiefe += 1;
        } else if t[k] == auf {
            tiefe -= 1;
            if tiefe == 0 {
                return Some(k);
            }
        }
    }
    None
}

/// The outer attributes right before `t[ende]`: the index of the first token inside each `#[`.
fn attribute_davor(t: &[String], ende: usize) -> Vec<usize> {
    let mut aus = Vec::new();
    let mut j = ende;
    while j > 0 && t[j - 1] == "]" {
        let Some(auf) = oeffnet(t, j - 1) else {
            break;
        };
        if auf == 0 || t[auf - 1] != "#" {
            break;
        }
        aus.push(auf + 1);
        j = auf - 1;
    }
    aus
}

/// The outer attributes right after `t[start..]`, as in [`attribute_davor`].
fn attribute_danach(t: &[String], start: usize) -> Vec<usize> {
    let mut aus = Vec::new();
    let mut j = start;
    while t.get(j).is_some_and(|s| s == "#") && t.get(j + 1).is_some_and(|s| s == "[") {
        aus.push(j + 2);
        j = schliesst(t, j + 1);
    }
    aus
}

/// The name of a `link` attribute at `t[i..]` (`link ( name = "x"`), as `x.dll` in lower case.
fn link_name_bei(t: &[String], i: usize) -> Option<String> {
    let teil = t.get(i..i + 5)?;
    if teil[0] != "link"
        || teil[1] != "("
        || teil[2] != "name"
        || teil[3] != "="
        || !teil[4].starts_with('"')
    {
        return None;
    }
    let n = teil[4].trim_matches('"').to_ascii_lowercase();
    Some(if Path::new(&n).extension().is_some_and(|x| x == "dll") {
        n
    } else {
        format!("{n}.dll")
    })
}

/// Every `#[link(name = "<x>")]` of a source text that a Windows build can see, as `<x>.dll` in lower case: one with a
/// `cfg` beside it that never holds under Windows does not count; one inside `cfg_attr` counts unless its predicate never
/// holds under Windows. Text in strings and comments does not count.
fn link_namen(text: &str) -> BTreeSet<String> {
    let t = zeichen(text);
    let mut aus = BTreeSet::new();
    for i in 0..t.len() {
        if t[i] != "#" || t.get(i + 1).is_none_or(|s| s != "[") {
            continue;
        }
        let ende = schliesst(&t, i + 1);
        if let Some(n) = link_name_bei(&t, i + 2) {
            let nachbarn = attribute_davor(&t, i)
                .into_iter()
                .chain(attribute_danach(&t, ende));
            if !nachbarn.into_iter().any(|a| cfg_nie_windows(&t, a)) {
                aus.insert(n);
            }
        } else if t.get(i + 2).is_some_and(|s| s == "cfg_attr")
            && t.get(i + 3).is_some_and(|s| s == "(")
        {
            let (wert, mut j) = cfg_unter_windows(&t, i + 4);
            while j < ende {
                if let Some(n) = link_name_bei(&t, j)
                    && wert != Some(false)
                {
                    aus.insert(n);
                }
                j += 1;
            }
        }
    }
    aus
}

/// The `mod <name>;` declarations of a source text: name, the `#[path]` value if any, and whether a `cfg` beside it
/// never holds under Windows.
fn mod_deklarationen(text: &str) -> Vec<(String, Option<String>, bool)> {
    let t = zeichen(text);
    let mut aus = Vec::new();
    for i in 0..t.len() {
        if t[i] != "mod" || t.get(i + 2).is_none_or(|s| s != ";") {
            continue;
        }
        // the visibility before `mod`: pub, pub(crate), pub(super), pub(in path)
        let mut j = i;
        if j > 0 && t[j - 1] == ")" {
            if let Some(auf) = oeffnet(&t, j - 1)
                && auf > 0
                && t[auf - 1] == "pub"
            {
                j = auf - 1;
            }
        } else if j > 0 && t[j - 1] == "pub" {
            j -= 1;
        }
        let attribute = attribute_davor(&t, j);
        let pfad = attribute.iter().find_map(|&a| {
            (t[a] == "path" && t.get(a + 1).is_some_and(|s| s == "="))
                .then(|| t.get(a + 2).map(|s| s.trim_matches('"').to_owned()))
                .flatten()
        });
        let nie = attribute.iter().any(|&a| cfg_nie_windows(&t, a));
        aus.push((t[i + 1].clone(), pfad, nie));
    }
    aus
}

/// Whether the source text says `#![cfg(...)]` with a predicate that never holds under Windows.
fn datei_nie_windows(text: &str) -> bool {
    let t = zeichen(text);
    (0..t.len()).any(|i| {
        t[i] == "#"
            && t.get(i + 1).is_some_and(|s| s == "!")
            && t.get(i + 2).is_some_and(|s| s == "[")
            && cfg_nie_windows(&t, i + 3)
    })
}

/// A path without `.` and `..`, by text.
fn normal(p: &Path) -> PathBuf {
    let mut aus = PathBuf::new();
    for k in p.components() {
        match k {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                aus.pop();
            }
            andere => aus.push(andere),
        }
    }
    aus
}

/// One source file, read once: its text, its `mod <name>;` declarations ([`mod_deklarationen`]) and whether it says
/// `#![cfg(...)]` with a predicate that never holds under Windows.
struct Quelle {
    text: String,
    mods: Vec<(String, Option<String>, bool)>,
    nie: bool,
}

/// Whether a Windows build compiles `datei` of the crate with the sources `quellen` under `src`. A file
/// does not count only if every `mod` that loads it has a `cfg` that never holds under Windows, if it says so itself with
/// `#![cfg(...)]`, or if the module that loads it does not count. A file that no `mod` loads counts (closed side).
fn unter_windows_gebaut(
    quellen: &BTreeMap<PathBuf, Quelle>,
    src: &Path,
    datei: &Path,
    tiefe: usize,
) -> bool {
    let Some(quelle) = quellen.get(datei) else {
        return true;
    };
    if quelle.nie {
        return false;
    }
    let wurzel = datei.parent() == Some(src)
        && matches!(
            datei.file_name().and_then(|n| n.to_str()),
            Some("lib.rs" | "main.rs")
        )
        || datei.parent() == Some(&src.join("bin"));
    if wurzel || tiefe > 32 {
        return true;
    }
    // every place that loads the file: `mod <name>;` in the parent module, or a `#[path]` that points at it
    let (ordner, modname) = if datei.file_name().is_some_and(|n| n == "mod.rs") {
        (
            datei.parent().and_then(Path::parent),
            datei.parent().and_then(Path::file_name),
        )
    } else {
        (datei.parent(), datei.file_stem())
    };
    let (Some(ordner), Some(modname)) = (ordner, modname.and_then(|n| n.to_str())) else {
        return true;
    };
    let mut eltern = vec![
        ordner.join("mod.rs"),
        ordner.join("lib.rs"),
        ordner.join("main.rs"),
    ];
    if ordner != src
        && let (Some(oben), Some(n)) = (ordner.parent(), ordner.file_name())
    {
        eltern.push(oben.join(n).with_extension("rs"));
    }
    let mut lader = Vec::new();
    for (p, q) in quellen {
        for (name, pfad, nie) in &q.mods {
            let trifft = match pfad {
                Some(x) => p
                    .parent()
                    .is_some_and(|o| normal(&o.join(x)) == normal(datei)),
                None => name == modname && eltern.contains(p),
            };
            if trifft {
                lader.push((p.clone(), *nie));
            }
        }
    }
    if lader.is_empty() {
        return true;
    }
    lader
        .iter()
        .any(|(p, nie)| !nie && unter_windows_gebaut(quellen, src, p, tiefe + 1))
}

/// The libraries that the sources of one crate under `src` name in `#[link]` and that a Windows build compiles.
fn windows_links(quellen: &BTreeMap<PathBuf, String>, src: &Path) -> BTreeSet<String> {
    let baum: BTreeMap<PathBuf, Quelle> = quellen
        .iter()
        .map(|(p, t)| {
            let q = Quelle {
                text: t.clone(),
                mods: mod_deklarationen(t),
                nie: datei_nie_windows(t),
            };
            (p.clone(), q)
        })
        .collect();
    baum.iter()
        .filter(|(p, _)| unter_windows_gebaut(&baum, src, p, 0))
        .flat_map(|(_, q)| link_namen(&q.text))
        .collect()
}

fn rs_dateien(dir: &Path, aus: &mut Vec<PathBuf>) {
    let Ok(eintraege) = fs::read_dir(dir) else {
        return;
    };
    for e in eintraege.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_dateien(&p, aus);
        } else if p.extension().is_some_and(|x| x == "rs") {
            aus.push(p);
        }
    }
}

/// The libraries the sources of `krate` and of its path dependencies name in `#[link]`, from the files a Windows build
/// compiles ([`windows_links`]).
fn quelltext_importe(crates: &Path, krate: &str) -> BTreeSet<String> {
    let mut offen = vec![krate.to_owned()];
    let mut besucht = BTreeSet::new();
    let mut dlls = BTreeSet::new();
    while let Some(k) = offen.pop() {
        if !besucht.insert(k.clone()) {
            continue;
        }
        let dir = crates.join(&k);
        offen.extend(pfad_abhaengigkeiten(&lese(&dir.join("Cargo.toml"))));
        let mut dateien = Vec::new();
        let src = dir.join("src");
        rs_dateien(&src, &mut dateien);
        let quellen: BTreeMap<PathBuf, String> = dateien
            .into_iter()
            .map(|d| {
                let t = lese(&d);
                (d, t)
            })
            .collect();
        dlls.extend(windows_links(&quellen, &src));
    }
    dlls
}

fn die_liste() -> Liste {
    liste_lesen(&lese(&rust_wurzel().join(IMPORTLISTE)))
        .unwrap_or_else(|f| panic!("{IMPORTLISTE}:\n{}", f.join("\n")))
}

#[test]
fn die_liste_ist_geschlossen_belegt_und_ohne_firewallapi() {
    let l = die_liste();
    assert!(l.knowndlls.contains("kernel32.dll"));
    assert!(!l.knowndlls.contains("firewallapi.dll"));
    assert!(!l.knowndlls.contains("fwbase.dll"));
}

#[test]
fn teil_a_die_link_stellen_der_ausgelieferten_crates_stehen_auf_der_liste() {
    let rust = rust_wurzel();
    let crates = rust.join("crates");
    let mut importe = Vec::new();
    for (pfad, quelle) in programme(&lese(&rust.join(WINDOWS_LISTE))) {
        if let Some(krate) = quelle
            .strip_prefix("bin:")
            .and_then(|r| r.split(':').next())
        {
            importe.push((name(&pfad), quelltext_importe(&crates, krate)));
        }
    }
    assert!(
        importe.len() >= 15,
        "zu wenige Programme: {}",
        importe.len()
    );
    let (rot, offen) = pruefen(&die_liste(), &importe);
    if !offen.is_empty() {
        eprintln!("offen bis zur Gegenprobe (Teil a):\n{}", offen.join("\n"));
    }
    assert!(
        rot.is_empty(),
        "statische Importe ohne Eintrag in {IMPORTLISTE}:\n{}",
        rot.join("\n")
    );
}

#[test]
fn gegenprobe_teil_a_ein_raw_dylib_import_einer_fremden_dll_ist_rot() {
    let l = die_liste();
    let quelle = "#[link(name = \"fwbase\", kind = \"raw-dylib\")]\nunsafe extern \"system\" {}\n#[link(name = \"kernel32\")]\nunsafe extern \"system\" {}\n";
    let namen = link_namen(quelle);
    assert_eq!(
        namen.iter().map(String::as_str).collect::<Vec<_>>(),
        ["fwbase.dll", "kernel32.dll"]
    );
    let (rot, _) = pruefen(&l, &[("wb-plattform".to_owned(), namen)]);
    assert_eq!(rot, ["wb-plattform: fwbase.dll"]);
    // firewallapi itself, as before the block
    let (rot, _) = pruefen(
        &l,
        &[(
            "wb-helfer".to_owned(),
            link_namen("#[link(name = \"firewallapi\", kind = \"raw-dylib\")]"),
        )],
    );
    assert_eq!(rot, ["wb-helfer: firewallapi.dll"]);
    // only the Windows sections count as dependencies
    let toml = "[dependencies]\na = { path = \"../a\" }\n[dev-dependencies]\nb = { path = \"../b\" }\n[target.'cfg(windows)'.dependencies]\nc = { path = \"../c\" }\n[target.'cfg(unix)'.dependencies]\nd = { path = \"../d\" }\n";
    assert_eq!(pfad_abhaengigkeiten(toml), ["a", "c"]);
}

/// A crate in memory under `/k/src`: path below `src` and text.
fn krate(dateien: &[(&str, &str)]) -> (BTreeMap<PathBuf, String>, PathBuf) {
    let src = PathBuf::from("/k/src");
    let quellen = dateien
        .iter()
        .map(|(p, t)| (src.join(p), (*t).to_owned()))
        .collect();
    (quellen, src)
}

fn namen(m: &BTreeSet<String>) -> Vec<&str> {
    m.iter().map(String::as_str).collect()
}

/// Part (a): a module behind a `cfg` that never holds under Windows (`target_os = "macos"`, `unix`, `not(windows)`) is not
/// compiled there, so its `#[link]` does not count; also not a file below it or one that says `#![cfg(unix)]`. In the same
/// crate a `#[link]` of the Windows module, of a module without `cfg`, of one behind a feature or `any(windows, ...)`, and of
/// a file that no `mod` loads still counts.
#[test]
fn teil_a_ein_macos_modul_zaehlt_nicht_und_ein_windows_modul_weiter() {
    let link = |n: &str| format!("#[link(name = \"{n}\")]\nextern \"C\" {{}}\n");
    let (quellen, src) = krate(&[
        (
            "lib.rs",
            "mod sys;\n#[cfg(feature = \"extra\")]\nmod extra;\n#[path = \"weg/mac_pfad.rs\"]\n#[cfg(target_os = \"macos\")]\nmod mac_pfad;\n",
        ),
        (
            "sys/mod.rs",
            "#[cfg(windows)]\n#[allow(unsafe_code)]\nmod windows;\n\n#[cfg(target_os = \"macos\")]\n#[allow(unsafe_code)]\npub(crate) mod macos;\n#[cfg(unix)] pub mod unix;\n#[cfg(not(windows))]\nmod nicht;\n#[cfg(any(windows, target_os = \"macos\"))]\nmod beide;\nmod immer;\nmod eigen;\n",
        ),
        ("sys/windows.rs", &link("fwbase")),
        (
            "sys/macos.rs",
            &(link("bsm")
                + "#[link(name = \"Security\", kind = \"framework\")]\nextern \"C\" {}\nmod tief;\n"),
        ),
        ("sys/macos/tief.rs", &link("tief_mac")),
        ("sys/unix.rs", &link("unix_lib")),
        ("sys/nicht.rs", &link("nicht_lib")),
        ("sys/beide.rs", &link("beide_lib")),
        ("sys/immer.rs", &link("kernel32")),
        (
            "sys/eigen.rs",
            &("#![cfg(unix)]\n".to_owned() + &link("eigen_lib")),
        ),
        ("extra.rs", &link("extra_lib")),
        ("weg/mac_pfad.rs", &link("pfad_mac")),
        ("lose.rs", &link("lose_lib")),
    ]);
    assert_eq!(
        namen(&windows_links(&quellen, &src)),
        [
            "beide_lib.dll",
            "extra_lib.dll",
            "fwbase.dll",
            "kernel32.dll",
            "lose_lib.dll"
        ]
    );
    // the same files without the cfg of the macOS module: its links count again
    let mut ohne = quellen.clone();
    ohne.insert(src.join("sys/mod.rs"), "mod macos;\n".to_owned());
    let alle = windows_links(&ohne, &src);
    assert!(
        alle.contains("bsm.dll") && alle.contains("security.dll") && alle.contains("tief_mac.dll"),
        "{alle:?}"
    );
}

/// Part (a) at the item: a `cfg` beside the `#[link]` that never holds under Windows hides it, before or after it; a
/// `cfg_attr` with `link` counts unless its predicate never holds under Windows; text in strings and comments is no link.
#[test]
fn teil_a_cfg_am_link_und_cfg_attr() {
    let quelle = "#[cfg(target_os = \"macos\")]\n#[link(name = \"CoreFoundation\", kind = \"framework\")]\nextern \"C\" {}\n\
                  #[link(name = \"ole32\")]\n#[cfg(unix)]\nextern \"system\" {}\n\
                  #[cfg(windows)]\n#[link(name = \"advapi32\")]\nextern \"system\" {}\n\
                  #[cfg_attr(windows, link(name = \"fwbase\", kind = \"raw-dylib\"))]\nextern \"system\" {}\n\
                  #[cfg_attr(target_os = \"macos\", link(name = \"bsm\"))]\nextern \"C\" {}\n\
                  // #[link(name = \"kommentar\")]\nconst S: &str = \"#[link(name = \\\"text\\\")]\";\n";
    assert_eq!(namen(&link_namen(quelle)), ["advapi32.dll", "fwbase.dll"]);
}

#[test]
fn gegenprobe_ein_eintrag_ohne_beleg_ist_rot() {
    let text = lese(&rust_wurzel().join(IMPORTLISTE));
    assert!(liste_lesen(&text).is_ok());
    let mit = |zeile: &str| liste_lesen(&format!("{text}\n{zeile}\n"));
    // a library slips from open into closed without the block
    let ohne = text.replacen(
        "offen|uiautomationcore.dll|Crate fenster|*|",
        "geschlossen|uiautomationcore.dll|block|werkbank-fenster|",
        1,
    );
    assert!(ohne != text, "Vorlage uiautomationcore fehlt");
    assert!(liste_lesen(&ohne).is_err());
    // closed with the block, but without 0 marks, without date, or for all programs
    assert!(mit("geschlossen|x1.dll|block|wb|Block E 12.12.2026 marken=2").is_err());
    assert!(mit("geschlossen|x2.dll|block|wb|Block E marken=0").is_err());
    assert!(mit("geschlossen|x3.dll|block|*|Block E 12.12.2026 marken=0").is_err());
    assert!(mit("geschlossen|x4.dll|block|wb|Block E 12.12.2026 marken=0").is_ok());
    // a KnownDLL that is none, another system library, firewallapi in any form
    assert!(mit("geschlossen|fwbase.dll|knowndll|*|KnownDLLs").is_err());
    assert!(mit("geschlossen|kernelbase.dll|system|*|Kern").is_err());
    assert!(mit("offen|firewallapi.dll|Crate plattform|*|Befund").is_err());
    assert!(mit("geschlossen|FirewallAPI.dll|block|wb|Block E 12.12.2026 marken=0").is_err());
    // a block entry holds only for its programs
    let l = liste_lesen(&format!(
        "{text}\ngeschlossen|x5.dll|block|wb-dienst|Block E 12.12.2026 marken=0\n"
    ))
    .expect("liste");
    assert_eq!(l.urteil("wb-dienst", "X5.DLL"), Urteil::Geschlossen);
    assert_eq!(l.urteil("wb-plattform", "x5.dll"), Urteil::Rot);
    assert_eq!(
        l.urteil("wb", "api-ms-win-core-synch-l1-2-0.dll"),
        Urteil::Geschlossen
    );
    assert_eq!(
        l.urteil("werkbank-fenster", "uiautomationcore.dll"),
        Urteil::Offen
    );
    for dll in ["dwmapi.dll", "uxtheme.dll"] {
        assert_eq!(
            l.urteil("werkbank-fenster", dll),
            Urteil::Geschlossen,
            "{dll}"
        );
        assert_eq!(l.urteil("wb-dienst", dll), Urteil::Rot, "{dll}");
    }
    assert_eq!(
        l.urteil("werkbank-fenster", "opengl32.dll"),
        Urteil::Geschlossen
    );
    assert_eq!(l.urteil("wb-dienst", "opengl32.dll"), Urteil::Rot);
}

// ---- part (b): the import tables of the build

fn u16_bei(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_bei(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn u64_bei(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

/// The names of the libraries in the import table and in the table of delayed imports of a PE file, in lower case.
fn pe_importe(b: &[u8]) -> Result<BTreeSet<String>, String> {
    let (mut namen, verzoegert) = pe_tabellen(b)?;
    namen.extend(verzoegert);
    Ok(namen)
}

/// The names of the libraries of a PE file, in lower case: the import table and the table of delayed imports, apart.
fn pe_tabellen(b: &[u8]) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let kaputt = || "keine PE-Datei".to_owned();
    if b.get(0..2) != Some(b"MZ") {
        return Err(kaputt());
    }
    let pe = u32_bei(b, 0x3C).ok_or_else(kaputt)? as usize;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err(kaputt());
    }
    let abschnitte = usize::from(u16_bei(b, pe + 6).ok_or_else(kaputt)?);
    let opt_laenge = usize::from(u16_bei(b, pe + 20).ok_or_else(kaputt)?);
    let opt = pe + 24;
    let (basis, verzeichnisse, anzahl_at) = match u16_bei(b, opt).ok_or_else(kaputt)? {
        0x20B => (
            u64_bei(b, opt + 24).ok_or_else(kaputt)?,
            opt + 112,
            opt + 108,
        ),
        0x10B => (
            u64::from(u32_bei(b, opt + 28).ok_or_else(kaputt)?),
            opt + 96,
            opt + 92,
        ),
        _ => return Err(kaputt()),
    };
    let anzahl = u32_bei(b, anzahl_at).ok_or_else(kaputt)? as usize;
    let tabelle = opt + opt_laenge;
    let datei = |rva: u64| -> Option<usize> {
        (0..abschnitte).find_map(|i| {
            let s = tabelle + 40 * i;
            let (vs, va) = (
                u64::from(u32_bei(b, s + 8)?),
                u64::from(u32_bei(b, s + 12)?),
            );
            let (rs, roh) = (
                u64::from(u32_bei(b, s + 16)?),
                u64::from(u32_bei(b, s + 20)?),
            );
            (rva >= va && rva < va + vs.max(rs)).then(|| usize::try_from(rva - va + roh).ok())?
        })
    };
    let text = |rva: u64| -> Option<String> {
        let a = datei(rva)?;
        let ende = a + b.get(a..)?.iter().position(|&c| c == 0)?;
        Some(String::from_utf8_lossy(&b[a..ende]).to_ascii_lowercase())
    };
    let (mut namen, mut verzoegert) = (BTreeSet::new(), BTreeSet::new());
    // the import table (directory 1): 20 bytes per entry, the name at +12, ended by an entry of zeros
    if anzahl > 1 {
        let rva = u64::from(u32_bei(b, verzeichnisse + 8).ok_or_else(kaputt)?);
        if rva != 0 {
            let mut at = datei(rva).ok_or_else(kaputt)?;
            while let Some(n) = u32_bei(b, at + 12).filter(|&n| n != 0) {
                namen.insert(text(u64::from(n)).ok_or_else(kaputt)?);
                at += 20;
            }
        }
    }
    // the delayed imports (directory 13): 32 bytes per entry, the name at +4; without bit 0 of the attributes a virtual address
    if anzahl > 13 {
        let rva = u64::from(u32_bei(b, verzeichnisse + 13 * 8).ok_or_else(kaputt)?);
        if rva != 0 {
            let mut at = datei(rva).ok_or_else(kaputt)?;
            while let Some(n) = u32_bei(b, at + 4).filter(|&n| n != 0) {
                let attr = u32_bei(b, at).ok_or_else(kaputt)?;
                let n = if attr & 1 == 1 {
                    u64::from(n)
                } else {
                    u64::from(n).wrapping_sub(basis)
                };
                verzoegert.insert(text(n).ok_or_else(kaputt)?);
                at += 32;
            }
        }
    }
    Ok((namen, verzoegert))
}

/// The delayed libraries of every `build.rs` of the crates, as `(programm, dlls)`; a call that cannot be read is red.
fn verzoegerte_aufrufe(crates: &Path) -> Vec<(String, Vec<String>)> {
    let mut aus = Vec::new();
    let mut dirs: Vec<PathBuf> = fs::read_dir(crates)
        .unwrap_or_else(|e| panic!("{}: {e}", crates.display()))
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        if let Ok(text) = fs::read_to_string(d.join("build.rs")) {
            aus.extend(
                dllsuche::bau::aufrufe_lesen(&text)
                    .unwrap_or_else(|f| panic!("{}: {f}", d.join("build.rs").display())),
            );
        }
    }
    aus
}

/// The red lines of the rule for delayed libraries: `<programm>: <dll> ...` for each library that a `build.rs` delays for
/// `programm` and that stands in its normal import table `normal`.
fn verzoegert_aber_normal(
    aufrufe: &[(String, Vec<String>)],
    programm: &str,
    normal: &BTreeSet<String>,
) -> Vec<String> {
    aufrufe
        .iter()
        .filter(|(p, _)| p == programm)
        .flat_map(|(_, dlls)| dlls)
        .filter(|d| normal.contains(&d.to_ascii_lowercase()))
        .map(|d| {
            format!("{programm}: {d} verzoegert gebaut, steht aber in der normalen Importtabelle")
        })
        .collect()
}

/// A PE32+ file of one section with the given imports and delayed imports, for the counter-probe.
fn kuenstliches_pe(importe: &[&str], verzoegert: &[&str]) -> Vec<u8> {
    let mut b = vec![0u8; 0x200 + 0x1000];
    let setze = |b: &mut Vec<u8>, at: usize, w: &[u8]| b[at..at + w.len()].copy_from_slice(w);
    setze(&mut b, 0, b"MZ");
    setze(&mut b, 0x3C, &0x40u32.to_le_bytes());
    setze(&mut b, 0x40, b"PE\0\0");
    setze(&mut b, 0x46, &1u16.to_le_bytes());
    setze(&mut b, 0x54, &240u16.to_le_bytes());
    let opt = 0x58;
    setze(&mut b, opt, &0x20Bu16.to_le_bytes());
    setze(&mut b, opt + 24, &0x1_4000_0000u64.to_le_bytes());
    setze(&mut b, opt + 108, &16u32.to_le_bytes());
    setze(&mut b, opt + 112 + 8, &0x1000u32.to_le_bytes());
    setze(&mut b, opt + 112 + 13 * 8, &0x1400u32.to_le_bytes());
    let s = opt + 240;
    for (feld, wert) in [(8, 0x1000u32), (12, 0x1000), (16, 0x1000), (20, 0x200)] {
        setze(&mut b, s + feld, &wert.to_le_bytes());
    }
    let mut name_rva = 0x1800u32;
    for (i, n) in importe.iter().enumerate() {
        setze(&mut b, 0x200 + 20 * i + 12, &name_rva.to_le_bytes());
        setze(&mut b, 0x200 + (name_rva as usize - 0x1000), n.as_bytes());
        name_rva += 0x40;
    }
    for (i, n) in verzoegert.iter().enumerate() {
        let at = 0x200 + 0x400 + 32 * i;
        setze(&mut b, at, &1u32.to_le_bytes());
        setze(&mut b, at + 4, &name_rva.to_le_bytes());
        setze(&mut b, 0x200 + (name_rva as usize - 0x1000), n.as_bytes());
        name_rva += 0x40;
    }
    b
}

#[test]
#[ignore = "Teil (b) braucht WB_WINDOWS_BIN (Stufenordner des Lieferbaus); die Stufe des Lieferbaus nach dem Bau ruft ihn mit --ignored"]
fn teil_b_die_importtabellen_der_ausgelieferten_programme_stehen_auf_der_liste() {
    let Some(wurzel) = std::env::var_os("WB_WINDOWS_BIN") else {
        panic!("Teil (b) nicht gelaufen: WB_WINDOWS_BIN fehlt");
    };
    let wurzel = PathBuf::from(wurzel);
    let rust = rust_wurzel();
    let liste = die_liste();
    let aufrufe = verzoegerte_aufrufe(&rust.join("crates"));
    let mut importe = Vec::new();
    let mut fehlt = Vec::new();
    let mut normal_statt_verzoegert = Vec::new();
    for (pfad, quelle) in programme(&lese(&rust.join(WINDOWS_LISTE))) {
        let datei = wurzel.join(&pfad);
        match fs::read(&datei) {
            Ok(b) => {
                let (mut namen, verzoegert) =
                    pe_tabellen(&b).unwrap_or_else(|e| panic!("{}: {e}", datei.display()));
                normal_statt_verzoegert.extend(verzoegert_aber_normal(
                    &aufrufe,
                    &bin_name(&pfad, &quelle),
                    &namen,
                ));
                namen.extend(verzoegert);
                importe.push((name(&pfad), namen));
            }
            Err(e) => fehlt.push(format!("{}: {e}", datei.display())),
        }
    }
    assert!(fehlt.is_empty(), "Programme fehlen:\n{}", fehlt.join("\n"));
    println!("statische_importe|programme={}", importe.len());
    assert!(!importe.is_empty(), "Teil (b): 0 Programme");
    let (rot, offen) = pruefen(&liste, &importe);
    eprintln!(
        "Teil (b): {} Programme, offen bis zur Gegenprobe:\n{}",
        importe.len(),
        offen.join("\n")
    );
    // an open entry no program imports any more goes from the list
    let alle: BTreeSet<&String> = importe.iter().flat_map(|(_, d)| d).collect();
    let veraltet: Vec<&str> = liste
        .eintraege
        .iter()
        .filter(|e| e.offen && !alle.contains(&e.dll))
        .map(|e| e.dll.as_str())
        .collect();
    assert!(
        rot.is_empty() && veraltet.is_empty() && normal_statt_verzoegert.is_empty(),
        "statische Importe ohne Eintrag in {IMPORTLISTE}:\n{}\noffene Eintraege ohne Import: {veraltet:?}\nverzoegert gebaut, aber normal importiert:\n{}",
        rot.join("\n"),
        normal_statt_verzoegert.join("\n")
    );
}

#[test]
fn gegenprobe_teil_b_eine_kuenstliche_importtabelle_mit_fremder_dll_ist_rot() {
    let pe = kuenstliches_pe(
        &["KERNEL32.dll", "fwbase.dll"],
        &["uiautomationcore.dll", "fwpolicyiomgr.dll"],
    );
    let namen = pe_importe(&pe).expect("pe");
    assert_eq!(
        namen.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "fwbase.dll",
            "fwpolicyiomgr.dll",
            "kernel32.dll",
            "uiautomationcore.dll"
        ]
    );
    let (rot, offen) = pruefen(&die_liste(), &[("werkbank-fenster".to_owned(), namen)]);
    assert_eq!(
        rot,
        [
            "werkbank-fenster: fwbase.dll",
            "werkbank-fenster: fwpolicyiomgr.dll"
        ]
    );
    assert_eq!(offen, ["werkbank-fenster: uiautomationcore.dll"]);
    // only known DLLs: green; a file that is no PE: an error, never an empty list
    let gruen = pe_importe(&kuenstliches_pe(&["kernel32.dll"], &[])).expect("pe");
    assert_eq!(
        pruefen(&die_liste(), &[("wb".to_owned(), gruen)]),
        (Vec::new(), Vec::new())
    );
    assert!(pe_importe(b"MZ kein PE").is_err());
    assert!(pe_importe(b"").is_err());
}

#[test]
fn gegenprobe_teil_b_eine_verzoegert_gebaute_dll_in_der_normalen_tabelle_ist_rot() {
    let aufrufe = verzoegerte_aufrufe(&rust_wurzel().join("crates"));
    let fenster: Vec<&str> = aufrufe
        .iter()
        .filter(|(p, _)| p == "werkbank-fenster")
        .flat_map(|(_, d)| d.iter().map(String::as_str))
        .collect();
    assert!(
        fenster.contains(&"opengl32.dll"),
        "build.rs des Fensters ohne opengl32: {aufrufe:?}"
    );
    // the build as wanted: every delayed library in the table of delayed imports only
    let gut = kuenstliches_pe(&["KERNEL32.dll", "USER32.dll"], &fenster);
    let (normal, verzoegert) = pe_tabellen(&gut).expect("pe");
    assert!(verzoegert.contains("opengl32.dll"));
    let rot = verzoegert_aber_normal(&aufrufe, "werkbank-fenster", &normal);
    assert!(
        rot.is_empty(),
        "nur verzoegert gebaut, trotzdem rot: {rot:?}"
    );
    // a copy with opengl32 in the normal table is red, in any case of the name
    let ohne: Vec<&str> = fenster
        .iter()
        .copied()
        .filter(|d| *d != "opengl32.dll")
        .collect();
    let schlecht = kuenstliches_pe(&["KERNEL32.dll", "OPENGL32.dll"], &ohne);
    let (normal, _) = pe_tabellen(&schlecht).expect("pe");
    assert_eq!(
        verzoegert_aber_normal(&aufrufe, "werkbank-fenster", &normal),
        [
            "werkbank-fenster: opengl32.dll verzoegert gebaut, steht aber in der normalen Importtabelle"
        ]
    );
    // the rule holds only for the program of the call; it closes no entry: uiautomationcore, delayed as well, stays open
    let fremd = verzoegert_aber_normal(&aufrufe, "wb-plattform", &normal);
    assert!(
        fremd.is_empty(),
        "Regel greift bei fremdem Programm: {fremd:?}"
    );
    assert_eq!(
        die_liste().urteil("werkbank-fenster", "uiautomationcore.dll"),
        Urteil::Offen
    );
}

#[test]
fn die_pflicht_dlls_sind_verzoegert_gebaut_und_die_programme_ausgeliefert() {
    let rust = rust_wurzel();
    let aufrufe = verzoegerte_aufrufe(&rust.join("crates"));
    let fehlt = pflicht_fehlt(&aufrufe);
    assert!(
        fehlt.is_empty(),
        "Pflicht-DLLs nicht verzoegert gebaut:\n{}",
        fehlt.join("\n")
    );
    let ausgeliefert: Vec<String> = programme(&lese(&rust.join(WINDOWS_LISTE)))
        .iter()
        .map(|(pfad, quelle)| bin_name(pfad, quelle))
        .collect();
    for (p, _) in PFLICHT_VERZOEGERT {
        assert!(
            ausgeliefert.iter().any(|a| a == p),
            "{p} steht nicht in {WINDOWS_LISTE}"
        );
    }
}

#[test]
fn gegenprobe_ohne_build_rs_aufruf_ist_die_pflicht_rot() {
    let crates = rust_wurzel().join("crates");
    for (krate, programm) in [
        ("modellweg", "modellweg"),
        ("halter", "werkbank-halter"),
        ("lauf", "werkbank-lauf"),
    ] {
        let echt = lese(&crates.join(krate).join("build.rs"));
        let aufruf = format!("dllsuche::bau::verzoegert(\"{programm}\", &[\"secur32.dll\"]);");
        assert!(echt.contains(&aufruf), "Vorlage in {krate}/build.rs fehlt");
        let ohne = echt.replacen(&aufruf, "", 1);
        let mut aufrufe: Vec<(String, Vec<String>)> = verzoegerte_aufrufe(&crates)
            .into_iter()
            .filter(|(p, _)| p != programm)
            .collect();
        aufrufe.extend(dllsuche::bau::aufrufe_lesen(&ohne).expect("build.rs ohne Aufruf"));
        assert_eq!(
            pflicht_fehlt(&aufrufe),
            [format!("{programm}: secur32.dll nicht verzoegert gebaut")]
        );
    }
}

#[test]
fn gegenprobe_teil_b_secur32_normal_ist_fuer_den_halter_unter_seinem_cargo_namen_rot() {
    let aufrufe = verzoegerte_aufrufe(&rust_wurzel().join("crates"));
    // the Windows list names the holder by its file, cargo by its bin
    assert_eq!(
        bin_name("lib/wb-halter.exe", "bin:halter:werkbank-halter"),
        "werkbank-halter"
    );
    assert_eq!(name("lib/wb-halter.exe"), "wb-halter");
    assert_eq!(bin_name("lib/bun/bun.exe", "fremd:bun"), "bun");
    let schlecht = kuenstliches_pe(&["KERNEL32.dll", "Secur32.dll"], &[]);
    let (normal, _) = pe_tabellen(&schlecht).expect("pe");
    for p in ["modellweg", "werkbank-halter", "werkbank-lauf"] {
        assert_eq!(
            verzoegert_aber_normal(&aufrufe, p, &normal),
            [format!(
                "{p}: secur32.dll verzoegert gebaut, steht aber in der normalen Importtabelle"
            )]
        );
    }
    // under the file name the rule would see no call of the holder
    let datei = verzoegert_aber_normal(&aufrufe, "wb-halter", &normal);
    assert!(
        datei.is_empty(),
        "Aufruf unter dem Dateinamen gefunden: {datei:?}"
    );
    // the build as wanted: secur32 delayed only
    let gut = kuenstliches_pe(&["KERNEL32.dll"], &["secur32.dll"]);
    let (normal, verzoegert) = pe_tabellen(&gut).expect("pe");
    assert!(verzoegert.contains("secur32.dll"));
    let rot = verzoegert_aber_normal(&aufrufe, "werkbank-halter", &normal);
    assert!(
        rot.is_empty(),
        "nur verzoegert gebaut, trotzdem rot: {rot:?}"
    );
}
