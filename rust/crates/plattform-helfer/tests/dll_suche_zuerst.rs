//! The service `wb-helfer` narrows the search for libraries as the first step of `main`, before the call is read and before the
//! service starts (contract `rust/spec/windows-einschluss/README.md`, addendum "DLL-Suche im Dienstweg").
//!
//! The test reads files only and runs on every system: the Windows list of the package names the service, and the first two
//! statements of `main` in `src/bin/wb_helfer.rs` are `#[cfg(windows)]` and the call of `dllsuche::haerten` with the program
//! name. The counter-probes change copies in memory, never the real file.

use std::fs;
use std::path::Path;

/// The program, its line in the Windows list of the package and the expected first statement under Windows.
const PROGRAMM: &str = "wb-helfer";
const LIEFERZEILE: &str = "dienst lib/wb-helfer.exe bin:plattform-helfer:wb-helfer";
const ERWARTET: &str = "if let Some(code) = dllsuche::haerten(\"wb-helfer\") {";

fn lese(teil: &str) -> String {
    let pfad = Path::new(env!("CARGO_MANIFEST_DIR")).join(teil);
    fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// The first two statements of the body of `fn main(`; blank lines and comments are skipped. The error names what stands there.
fn pruefe_main(text: &str, erwartet: &str) -> Result<(), String> {
    let zeilen: Vec<&str> = text.lines().collect();
    let Some(kopf) = zeilen
        .iter()
        .position(|z| z.trim_start().starts_with("fn main("))
    else {
        return Err("keine Funktion `fn main(`".to_string());
    };
    let Some(ende) = (kopf..zeilen.len()).find(|&j| zeilen[j].trim_end().ends_with('{')) else {
        return Err("kein Rumpf von `fn main(`".to_string());
    };
    let anfang: Vec<&str> = zeilen[ende + 1..]
        .iter()
        .map(|z| z.trim())
        .filter(|z| !z.is_empty() && !z.starts_with("//"))
        .take(2)
        .collect();
    if anfang == ["#[cfg(windows)]", erwartet] {
        Ok(())
    } else {
        Err(format!(
            "erste Anweisungen: {}, erwartet: #[cfg(windows)] | {erwartet}",
            anfang.join(" | ")
        ))
    }
}

#[test]
fn der_helfer_haertet_die_dll_suche_als_ersten_schritt_von_main() {
    let liste = lese("../../paket/windows-x64/lieferumfang.txt");
    assert!(
        liste.lines().any(|z| z.trim() == LIEFERZEILE),
        "{PROGRAMM}: die Zeile `{LIEFERZEILE}` fehlt in der Windows-Liste"
    );
    assert_eq!(pruefe_main(&lese("src/bin/wb_helfer.rs"), ERWARTET), Ok(()));
}

#[test]
fn gegenprobe_ohne_schritt_spaeter_oder_mit_falschem_namen_ist_rot() {
    let text = lese("src/bin/wb_helfer.rs");
    let vorab = format!("    #[cfg(windows)]\n    {ERWARTET}");
    assert!(
        text.contains(&vorab),
        "Vorlage in src/bin/wb_helfer.rs fehlt"
    );
    // without the step: the body starts with the service
    let ohne = text.replacen(&vorab, "    if false {", 1);
    assert!(pruefe_main(&ohne, ERWARTET).is_err());
    // the step after another statement
    let spaeter = text.replacen(&vorab, &format!("    let _vorab = 1;\n{vorab}"), 1);
    let Err(rot) = pruefe_main(&spaeter, ERWARTET) else {
        panic!("Gegenprobe: Schritt nicht an erster Stelle nicht rot");
    };
    assert!(rot.contains("let _vorab = 1;"), "{rot}");
    // a wrong program name
    let falsch = text.replacen("haerten(\"wb-helfer\")", "haerten(\"helfer\")", 1);
    assert!(falsch != text, "Vorlage des Namens fehlt");
    assert!(pruefe_main(&falsch, ERWARTET).is_err());
    // the step without `#[cfg(windows)]` in front
    let ohne_cfg = text.replacen(
        "    #[cfg(windows)]\n    if let Some(code) = dllsuche",
        "    if let Some(code) = dllsuche",
        1,
    );
    assert!(pruefe_main(&ohne_cfg, ERWARTET).is_err());
}

/// `firewallapi.dll` is no static import (addendum "DLL-Suche im Dienstweg", point 3): `src/sys/windows.rs` has no
/// `#[link(name = "firewallapi"` and declares no function of it, and it loads the library with `LoadLibraryExW` and
/// `LOAD_LIBRARY_SEARCH_SYSTEM32` (0x800). Whitespace does not count. The error names the first finding.
fn pruefe_firewallapi(text: &str) -> Result<(), String> {
    let k: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if k.contains("#[link(name=\"firewallapi\"") {
        return Err("statischer Import von firewallapi".to_string());
    }
    if k.contains("fnNetworkIsolation") {
        return Err("Deklaration einer Funktion von firewallapi".to_string());
    }
    if !k.contains("constNUR_SYSTEM32:u32=0x0000_0800;") {
        return Err("NUR_SYSTEM32 ist nicht 0x800".to_string());
    }
    if !k.contains("LoadLibraryExW(name.as_ptr(),std::ptr::null_mut(),NUR_SYSTEM32)")
        || !k.contains("breit(\"firewallapi.dll\")")
    {
        return Err("firewallapi.dll wird nicht aus System32 geladen".to_string());
    }
    Ok(())
}

#[test]
fn firewallapi_kommt_zur_laufzeit_aus_system32() {
    assert_eq!(pruefe_firewallapi(&lese("src/sys/windows.rs")), Ok(()));
}

#[test]
fn gegenprobe_statischer_import_von_firewallapi_ist_rot() {
    let text = lese("src/sys/windows.rs");
    // the static import of the block of 12.12.2026
    let statisch = format!(
        "{text}\n#[link(name = \"firewallapi\", kind = \"raw-dylib\")]\nunsafe extern \"system\" {{}}\n"
    );
    assert_eq!(
        pruefe_firewallapi(&statisch),
        Err("statischer Import von firewallapi".to_string())
    );
    // a declaration of a function of it, in another block
    let deklariert = format!(
        "{text}\nunsafe extern \"system\" {{\n    fn NetworkIsolationGetAppContainerConfig(a: *mut u32) -> u32;\n}}\n"
    );
    assert!(pruefe_firewallapi(&deklariert).is_err());
    // another flag than System32
    let flagge = text.replacen("0x0000_0800;", "0x0000_1000;", 1);
    assert!(flagge != text, "Vorlage der Flagge fehlt");
    assert!(pruefe_firewallapi(&flagge).is_err());
    // the plain search order
    let ohne = text.replacen(
        "std::ptr::null_mut(), NUR_SYSTEM32)",
        "std::ptr::null_mut(), 0)",
        1,
    );
    assert!(ohne != text, "Vorlage des Ladens fehlt");
    assert!(pruefe_firewallapi(&ohne).is_err());
}
