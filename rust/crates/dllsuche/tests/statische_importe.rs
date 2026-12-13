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
//!   dependencies. It runs on every system. It does not see the imports of `std` or of foreign crates; the libraries of the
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

use std::collections::BTreeSet;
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

/// Every `#[link(name = "<x>"` of a source text, as `<x>.dll` in lower case. Whitespace does not count.
fn link_namen(text: &str) -> BTreeSet<String> {
    let k: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    k.split("#[link(name=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(|n| {
            let n = n.to_ascii_lowercase();
            if Path::new(&n).extension().is_some_and(|x| x == "dll") {
                n
            } else {
                format!("{n}.dll")
            }
        })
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

/// The libraries the sources of `krate` and of its path dependencies name in `#[link]`.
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
        rs_dateien(&dir.join("src"), &mut dateien);
        for d in dateien {
            dlls.extend(link_namen(&lese(&d)));
        }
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
