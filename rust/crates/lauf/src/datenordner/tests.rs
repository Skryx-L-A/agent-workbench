use std::path::PathBuf;

use serde_json::Value;

use super::{DatenordnerFehler, GRUND, Lage, datenordner_von, endpfad, lage, pruefen};
use crate::fehler::Fehler;

/// A stand-in for `CompareStringOrdinal` with `bIgnoreCase` TRUE in the pure tests: ASCII case only. Under Windows the system
/// decides.
fn gleich(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

const LOKAL: &str = r"C:\Users\beispiel\AppData\Local\agent-workbench";
const PROGRAMM: &str = r"C:\ProgramData\agent-workbench";

fn beide() -> [String; 2] {
    [LOKAL.to_owned(), PROGRAMM.to_owned()]
}

#[test]
fn the_data_folder_hangs_below_the_final_path_of_the_root() {
    assert_eq!(datenordner_von(r"C:\Users\beispiel\AppData\Local"), LOKAL);
    assert_eq!(datenordner_von(r"C:\ProgramData\"), PROGRAMM);
    assert_eq!(datenordner_von(r"D:\"), r"D:\agent-workbench");
}

#[test]
fn equal_below_and_above_are_refused() {
    for (a, soll) in [
        (LOKAL, Lage::Gleich),
        (
            r"C:\Users\beispiel\AppData\Local\agent-workbench\sitzung",
            Lage::Darunter,
        ),
        (
            r"C:\Users\beispiel\AppData\Local\agent-workbench\a\b",
            Lage::Darunter,
        ),
        (r"C:\Users\beispiel\AppData\Local", Lage::Darueber),
        (r"C:\Users\beispiel\AppData", Lage::Darueber),
        (r"C:\Users\beispiel", Lage::Darueber),
        (PROGRAMM, Lage::Gleich),
        (r"C:\ProgramData\agent-workbench\halter", Lage::Darunter),
        (r"C:\ProgramData", Lage::Darueber),
    ] {
        assert_eq!(
            pruefen(a, &beide(), gleich),
            Err(DatenordnerFehler::Geschuetzt(soll)),
            "{a}"
        );
    }
}

#[test]
fn siblings_and_longer_names_pass() {
    for a in [
        r"C:\Users\beispiel\AppData\Local\agent-workbench2",
        r"C:\Users\beispiel\AppData\Local\agent-workbench2\sitzung",
        r"C:\Users\beispiel\AppData\Local\agent-workbench-alt",
        r"C:\Users\beispiel\AppData\Local\x-agent-workbench",
        r"C:\Users\beispiel\AppData\Local\agent-workbench.alt\sitzung",
        r"C:\Users\beispiel\AppData\LocalLow",
        r"C:\Users\beispiel\AppData\LocalLow\agent-workbench",
        r"C:\Users\beispiel\AppData\Locale",
        r"C:\Users\beispiel\Projekte\agent-workbench",
        r"C:\ProgramData2",
        r"C:\ProgramData2\agent-workbench",
        r"C:\Program",
        r"C:\heim\beispiel",
        r"D:\ProgramData\agent-workbench",
    ] {
        assert_eq!(pruefen(a, &beide(), gleich), Ok(()), "{a}");
    }
}

#[test]
fn a_backslash_at_the_end_changes_nothing() {
    assert_eq!(
        lage(&format!("{LOKAL}\\"), LOKAL, gleich),
        Some(Lage::Gleich)
    );
    assert_eq!(
        lage(LOKAL, &format!("{LOKAL}\\"), gleich),
        Some(Lage::Gleich)
    );
    assert_eq!(
        lage(r"C:\Users\beispiel\AppData\Local\", LOKAL, gleich),
        Some(Lage::Darueber)
    );
    assert_eq!(
        lage(
            r"C:\Users\beispiel\AppData\Local\agent-workbench2\",
            LOKAL,
            gleich
        ),
        None
    );
}

#[test]
fn case_does_not_count() {
    for (a, soll) in [
        (
            r"c:\users\BEISPIEL\appdata\local\AGENT-WORKBENCH",
            Lage::Gleich,
        ),
        (
            r"C:\USERS\beispiel\APPDATA\LOCAL\Agent-Workbench\Sitzung",
            Lage::Darunter,
        ),
        (r"c:\users\beispiel\appdata\LOCAL", Lage::Darueber),
        (r"c:\programdata", Lage::Darueber),
    ] {
        assert_eq!(
            pruefen(a, &beide(), gleich),
            Err(DatenordnerFehler::Geschuetzt(soll)),
            "{a}"
        );
    }
    // without the case rule of the caller the same paths are not equal: the rule comes from `gleich` alone
    assert_eq!(
        lage(r"c:\programdata", PROGRAMM, |a: &str, b: &str| a == b),
        None
    );
}

#[test]
fn the_drive_root_is_above_every_data_folder_on_its_drive() {
    assert_eq!(lage(r"C:\", LOKAL, gleich), Some(Lage::Darueber));
    assert_eq!(lage(r"c:\", PROGRAMM, gleich), Some(Lage::Darueber));
    assert_eq!(lage(r"D:\", PROGRAMM, gleich), None);
    assert_eq!(
        lage(r"D:\", r"D:\agent-workbench", gleich),
        Some(Lage::Darueber)
    );
    assert_eq!(
        lage(r"D:\agent-workbench", &datenordner_von(r"D:\"), gleich),
        Some(Lage::Gleich)
    );
}

#[test]
fn the_length_counts_in_utf16_units() {
    // U+1D11E takes two UTF-16 units; a prefix that would end inside it is no prefix
    let daten = "C:\\Daten\u{1d11e}\\agent-workbench";
    assert_eq!(
        lage("C:\\Daten\u{1d11e}\\agent-workbench\\x", daten, gleich),
        Some(Lage::Darunter)
    );
    assert_eq!(
        lage("C:\\Daten\u{1d11e}", daten, gleich),
        Some(Lage::Darueber)
    );
    assert_eq!(lage("C:\\Daten\u{1d11e}x", daten, gleich), None);
    assert_eq!(lage("C:\\Datenxx\\agent-workbench", daten, gleich), None);
}

#[test]
fn every_refusal_ends_with_69_and_einschluss_fehlt() {
    for f in [
        DatenordnerFehler::Geschuetzt(Lage::Gleich),
        DatenordnerFehler::Geschuetzt(Lage::Darunter),
        DatenordnerFehler::Geschuetzt(Lage::Darueber),
        DatenordnerFehler::Wurzel,
    ] {
        assert_eq!(f.fehler(), Fehler::EinschlussFehlt);
        assert_eq!(f.fehler().exitcode(), 69);
        assert_eq!(
            f.fehler().zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n"
        );
    }
    assert_eq!(
        DatenordnerFehler::Geschuetzt(Lage::Gleich).grund(),
        Some("einschluss.pfad_geschuetzt")
    );
    assert_eq!(DatenordnerFehler::Wurzel.grund(), None);
}

#[test]
fn the_final_path_loses_its_prefix_and_needs_a_drive() {
    assert_eq!(
        endpfad(r"\\?\C:\Users\beispiel\AppData\Local"),
        Some(r"C:\Users\beispiel\AppData\Local")
    );
    assert_eq!(endpfad(r"\\?\D:\"), Some(r"D:\"));
    assert_eq!(endpfad(r"C:\Users\beispiel"), None, "without prefix");
    assert_eq!(endpfad(r"\\?\UNC\server\share\x"), None);
    assert_eq!(
        endpfad(r"\\?\Volume{00000000-0000-0000-0000-000000000000}\x"),
        None
    );
}

fn faelle_ordner() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

fn json(pfad: &PathBuf) -> Value {
    let text = std::fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// The twelve cases `aufruf-ordner-{gleich,unter,ueber}-daten-{lokal,programmdaten}[-gegenprobe]` of the contract: the known
/// folder of the case gives its data folder, the other root keeps its usual place; a case that expects
/// `einschluss.pfad_geschuetzt` is refused, a counter-case passes.
#[test]
fn the_twelve_cases_of_the_contract() {
    let ordner = faelle_ordner();
    let mut namen: Vec<String> = std::fs::read_dir(ordner.join("faelle"))
        .expect("faelle")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("aufruf-ordner-")
                && (n.contains("-daten-lokal") || n.contains("-daten-programmdaten"))
        })
        .collect();
    namen.sort();
    assert_eq!(namen.len(), 12, "{namen:?}");
    let mut abgelehnt = 0;
    for name in &namen {
        let fall = json(&ordner.join("faelle").join(name));
        let soll = json(&ordner.join("erwartet").join(name));
        assert_eq!(fall["form"], "aufruf", "{name}");
        let lage_ = &fall["lage"];
        let arbeitsordner = lage_["start_aendern"]["arbeitsordner"]
            .as_str()
            .expect("arbeitsordner");
        let bekannt = lage_["knownfolder"].as_str().expect("knownfolder");
        let (id, wurzel) = bekannt.split_once(" = ").expect("knownfolder form");
        let daten = match id {
            "FOLDERID_LocalAppData" => [datenordner_von(wurzel), PROGRAMM.to_owned()],
            "FOLDERID_ProgramData" => [LOKAL.to_owned(), datenordner_von(wurzel)],
            andere => panic!("{name}: {andere}"),
        };
        let ergebnis = pruefen(arbeitsordner, &daten, gleich);
        if soll["grund"] == GRUND {
            abgelehnt += 1;
            assert_eq!(soll["exit"], 69, "{name}");
            let f = ergebnis.expect_err(name);
            assert!(matches!(f, DatenordnerFehler::Geschuetzt(_)), "{name}");
            assert_eq!(soll["stderr"], f.fehler().zeile().trim_end(), "{name}");
            let teil = if name.contains("-gleich-") {
                Lage::Gleich
            } else if name.contains("-unter-") {
                Lage::Darunter
            } else {
                Lage::Darueber
            };
            assert_eq!(f, DatenordnerFehler::Geschuetzt(teil), "{name}");
        } else {
            assert!(name.ends_with("-gegenprobe.json"), "{name}");
            assert_eq!(soll["agent"], "laeuft", "{name}");
            assert_eq!(ergebnis, Ok(()), "{name}");
        }
    }
    assert_eq!(abgelehnt, 6);
}
