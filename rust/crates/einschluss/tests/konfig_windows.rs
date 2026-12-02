//! Outside tests of the enclosure file under Windows: the cases of the form `konfig` of the contract
//! (`rust/spec/windows-einschluss`) and the order of the stages 1 to 13. The rule for a Windows path itself has its
//! tests in the crate `winpfad`, its one place.
//!
//! The reader and stages 10 and 11 are pure, and stages 12 and 13 run against a stand-in file system, so all of this runs
//! on every host. The real stages 12 and 13 run in the VM.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use einschluss::konfig_windows::{
    DateisystemFehler, Einschlussdatei, FASSUNG, GROESSE_MAX, KonfigFehler, LISTE_MAX, Ordner,
    OrdnerFehler, Schutzordner, Shell, Wurzeln, dateisystem_pruefen, lesen, liegt_unter,
    wurzeln_pruefen,
};
use einstellungen::json::{self, Wert, feld};

// ---- the cases of the contract ------------------------------------------------------------------------------------

/// Decodes standard base 64; padding ends the input.
fn base64_decode(text: &str) -> Vec<u8> {
    let digit = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut bits = 0_u32;
    let mut count = 0;
    for value in text.bytes().map_while(digit) {
        bits = (bits << 6) | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push(u8::try_from((bits >> count) & 0xff).expect("masked to one byte"));
        }
    }
    out
}

fn read_json(path: &Path) -> Vec<(String, Wert)> {
    let bytes = fs::read(path).expect("case file is readable");
    match json::lesen(&bytes) {
        Ok(Wert::Objekt(felder)) => felder,
        other => panic!("{}: not a JSON object: {other:?}", path.display()),
    }
}

fn text_of<'a>(felder: &'a [(String, Wert)], name: &str) -> Option<&'a str> {
    match feld(felder, name) {
        Some(Wert::Text(text)) => Some(text),
        _ => None,
    }
}

/// The folder of the contract. The path stands alone in the string so that the mutation gate finds the crate that reads
/// it (`../../spec/windows-einschluss`), and the folders `faelle` and `erwartet` are joined after it.
fn vertrag() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

/// The stages 10 and 11 of the contract: pure, with the protected folders of the example as input.
const STUFEN_REIN: [&str; 2] = ["einschluss.pfad_ueberlappt", "einschluss.pfad_geschuetzt"];

/// The stages 12 and 13 of the contract: they need the file system, so a case with one of these codes runs in the VM only.
const STUFEN_VM: [&str; 2] = ["einschluss.pfad_fehlt", "einschluss.pfad_umgelenkt"];

/// The protected folders of the cases as the system names them: the person `beispiel` on drive `C:`.
fn namen() -> Wurzeln {
    Wurzeln {
        profilordner: r"C:\Users\beispiel".to_owned(),
        windows_ordner: r"C:\Windows".to_owned(),
        programme_ordner: r"C:\Program Files".to_owned(),
    }
}

/// The protected folders of the cases without a redirection: each final path is the named path.
fn beispiel() -> Schutzordner {
    Schutzordner {
        namen: namen(),
        endpfade: namen(),
    }
}

/// The protected folders with the profile redirected to `D:\Profile\beispiel`: the system names `C:\Users\beispiel`, the
/// final path of its open handle is the real place.
fn umgelenkt() -> Schutzordner {
    Schutzordner {
        namen: namen(),
        endpfade: Wurzeln {
            profilordner: PROFIL_ECHT.to_owned(),
            ..namen()
        },
    }
}

/// The real place of the redirected profile of [`umgelenkt`].
const PROFIL_ECHT: &str = r"D:\Profile\beispiel";

/// A stand-in file system for stages 12 and 13: the paths in `fehlt` are missing, those in `umgelenkt` are redirected, every
/// other path is a folder without a redirection. Those in `umgelenkt_offen` the open itself refuses as redirected (a junction a
/// standard account may not follow). It writes down every call in order.
#[derive(Default)]
struct Dateisystem {
    fehlt: Vec<&'static str>,
    umgelenkt: Vec<&'static str>,
    umgelenkt_offen: Vec<&'static str>,
    system: Vec<&'static str>,
    spur: RefCell<Vec<String>>,
}

impl Ordner for Dateisystem {
    type Griff = String;

    fn oeffnen(&self, pfad: &str) -> Result<String, OrdnerFehler> {
        self.spur.borrow_mut().push(format!("oeffnen {pfad}"));
        if self.fehlt.contains(&pfad) {
            Err(OrdnerFehler::Fehlt)
        } else if self.umgelenkt_offen.contains(&pfad) {
            Err(OrdnerFehler::Umgelenkt)
        } else if self.system.contains(&pfad) {
            Err(OrdnerFehler::System)
        } else {
            Ok(pfad.to_owned())
        }
    }

    fn nicht_umgelenkt(&self, pfad: &str, griff: &String) -> Result<(), OrdnerFehler> {
        self.spur.borrow_mut().push(format!("umgelenkt {pfad}"));
        assert_eq!(pfad, griff, "the handle belongs to its path");
        if self.umgelenkt.contains(&pfad) {
            Err(OrdnerFehler::Umgelenkt)
        } else {
            Ok(())
        }
    }
}

#[test]
#[allow(clippy::print_stderr)]
fn every_case_of_the_form_konfig_gives_the_expected_code_or_is_valid() {
    let faelle = vertrag().join("faelle");
    let erwartet = vertrag().join("erwartet");
    let mut namen: Vec<PathBuf> = fs::read_dir(&faelle)
        .expect("case folder exists")
        .map(|e| e.expect("entry is readable").path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    namen.sort();
    let (mut gesamt, mut gebaut_fehler, mut gebaut_gueltig, mut rein, mut nur_vm) = (0, 0, 0, 0, 0);
    let fs_gut = Dateisystem::default();
    let mut fehlschlaege = Vec::new();
    for pfad in &namen {
        let fall = read_json(pfad);
        if text_of(&fall, "form") != Some("konfig") {
            continue;
        }
        gesamt += 1;
        let bytes = match (text_of(&fall, "text"), text_of(&fall, "b64")) {
            (Some(text), None) => text.as_bytes().to_vec(),
            (None, Some(b64)) => base64_decode(b64),
            _ => panic!("{}: needs text or b64", pfad.display()),
        };
        let soll = read_json(&erwartet.join(pfad.file_name().expect("file name")));
        let ergebnis = lesen(&bytes);
        let name = pfad.display();
        match (feld(&soll, "gueltig"), text_of(&soll, "code")) {
            (Some(Wert::Bool(true)), None) => match ergebnis {
                Ok(datei) => match dateisystem_pruefen(&datei, &beispiel(), &fs_gut) {
                    // valid through stage 13 with folders that exist and are not redirected
                    Ok(_) => gebaut_gueltig += 1,
                    Err(f) => {
                        fehlschlaege.push(format!("{name}: stages 10 to 13 refused with {f}"));
                    }
                },
                Err(f) => fehlschlaege.push(format!("{name}: rejected with {f}, expected valid")),
            },
            (Some(Wert::Bool(false)), Some(code)) if STUFEN_REIN.contains(&code) => {
                // the violation lies in stages 10 or 11: the reader passes the file and the pure stages refuse it
                match ergebnis.map(|d| dateisystem_pruefen(&d, &beispiel(), &fs_gut).map(|_| ())) {
                    Ok(Err(f)) if f.code() == Some(code) => rein += 1,
                    Ok(Err(f)) => fehlschlaege.push(format!("{name}: code {f}, expected {code}")),
                    Ok(Ok(())) => fehlschlaege.push(format!("{name}: accepted, expected {code}")),
                    Err(f) => {
                        fehlschlaege.push(format!("{name}: rejected with {f}, expected {code}"));
                    }
                }
            }
            (Some(Wert::Bool(false)), Some(code)) if STUFEN_VM.contains(&code) => {
                // stages 12 and 13 need the real file system: the file must pass stages 1 to 11
                match ergebnis.map(|d| wurzeln_pruefen(&d, &beispiel())) {
                    Ok(Ok(())) => nur_vm += 1,
                    Ok(Err(f)) => fehlschlaege.push(format!("{name}: code {f}, expected {code}")),
                    Err(f) => {
                        fehlschlaege.push(format!("{name}: rejected with {f}, expected {code}"));
                    }
                }
            }
            (Some(Wert::Bool(false)), Some(code)) => match ergebnis {
                Ok(_) => fehlschlaege.push(format!("{name}: accepted, expected {code}")),
                Err(f) if f.code() == code => gebaut_fehler += 1,
                Err(f) => fehlschlaege.push(format!("{name}: code {f}, expected {code}")),
            },
            _ => fehlschlaege.push(format!("{name}: expectation has an unknown form")),
        }
    }
    eprintln!(
        "enclosure file: {gesamt} cases of the form konfig: {gebaut_fehler} with a code of stages 1 to 9, {rein} with a code of stages 10 and 11, {gebaut_gueltig} valid, {nur_vm} for stages 12 and 13 in the VM only"
    );
    assert!(
        fehlschlaege.is_empty(),
        "{} of {gesamt} cases failed:\n{}",
        fehlschlaege.len(),
        fehlschlaege.join("\n")
    );
    assert!(gesamt > 0, "no case of the form konfig");
    assert!(rein > 0, "no case of stages 10 and 11");
    assert_eq!(gesamt, gebaut_fehler + gebaut_gueltig + rein + nur_vm);
}

#[test]
fn the_cases_reach_every_stage_from_1_to_9_and_the_open_ones() {
    let faelle = vertrag().join("faelle");
    let erwartet = vertrag().join("erwartet");
    let mut codes = Vec::new();
    for e in fs::read_dir(&faelle).expect("case folder exists") {
        let pfad = e.expect("entry is readable").path();
        if pfad.extension().is_none_or(|x| x != "json") {
            continue;
        }
        if text_of(&read_json(&pfad), "form") != Some("konfig") {
            continue;
        }
        let soll = read_json(&erwartet.join(pfad.file_name().expect("file name")));
        if let Some(code) = text_of(&soll, "code") {
            codes.push(code.to_owned());
        }
    }
    for stufe in [
        KonfigFehler::ZuGross,
        KonfigFehler::JsonUngueltig,
        KonfigFehler::SchluesselUnbekannt,
        KonfigFehler::SchluesselFehlt,
        KonfigFehler::TypFalsch,
        KonfigFehler::FassungUnbekannt,
        KonfigFehler::ListeGrenze,
        KonfigFehler::PfadForm,
        KonfigFehler::ShellUnbekannt,
    ] {
        assert!(
            codes.iter().any(|c| c == stufe.code()),
            "no case for {stufe}"
        );
    }
}

// ---- the reader ---------------------------------------------------------------------------------------------------

const GUT: &str = r#"{"fassung":1,"projektwurzeln":["C:\\Users\\beispiel\\Projekte"],"programmordner":["C:\\Users\\beispiel\\AppData\\Local\\Programs\\werkbank-harness"],"shell":"powershell"}"#;

fn lesen_text(text: &str) -> Result<Einschlussdatei, KonfigFehler> {
    lesen(text.as_bytes())
}

/// The good file with the value of one key replaced by `roh` (JSON text).
fn mit(schluessel: &str, roh: &str) -> String {
    let mut felder = vec![
        ("fassung", "1"),
        ("projektwurzeln", r#"["C:\\Projekte"]"#),
        ("programmordner", r#"["C:\\Programme"]"#),
        ("shell", r#""powershell""#),
    ];
    for (name, wert) in &mut felder {
        if *name == schluessel {
            *wert = roh;
        }
    }
    let teile: Vec<String> = felder.iter().map(|(n, w)| format!("\"{n}\":{w}")).collect();
    format!("{{{}}}", teile.join(","))
}

#[test]
fn a_good_file_gives_its_four_fields_and_passes_stages_10_to_13() {
    let datei = lesen_text(GUT).expect("good file");
    assert_eq!(datei.fassung, FASSUNG);
    assert_eq!(datei.projektwurzeln, ["C:\\Users\\beispiel\\Projekte"]);
    assert_eq!(
        datei.programmordner,
        ["C:\\Users\\beispiel\\AppData\\Local\\Programs\\werkbank-harness"]
    );
    assert_eq!(datei.shell, Shell::Powershell);
    let fs = Dateisystem::default();
    let offen = dateisystem_pruefen(&datei, &beispiel(), &fs).expect("stages 10 to 13 pass");
    assert_eq!(offen.projektwurzeln, datei.projektwurzeln);
    assert_eq!(offen.programmordner, datei.programmordner);
    // stage 12 opens every folder before stage 13 checks any handle
    assert_eq!(
        *fs.spur.borrow(),
        [
            r"oeffnen C:\Users\beispiel\Projekte",
            r"oeffnen C:\Users\beispiel\AppData\Local\Programs\werkbank-harness",
            r"umgelenkt C:\Users\beispiel\Projekte",
            r"umgelenkt C:\Users\beispiel\AppData\Local\Programs\werkbank-harness",
        ]
    );
}

// ---- stages 10 to 13 ----------------------------------------------------------------------------------------------

/// A file with the given project roots and program folders, through stages 1 to 9.
fn datei(wurzeln: &[&str], programme: &[&str]) -> Einschlussdatei {
    let liste = |l: &[&str]| -> String {
        let teile: Vec<String> = l.iter().map(|p| json_text(p)).collect();
        format!("[{}]", teile.join(","))
    };
    let text = format!(
        r#"{{"fassung":1,"projektwurzeln":{},"programmordner":{},"shell":"powershell"}}"#,
        liste(wurzeln),
        liste(programme)
    );
    lesen_text(&text).expect("stages 1 to 9 pass")
}

fn stufen_10_11(wurzeln: &[&str], programme: &[&str]) -> Result<(), DateisystemFehler> {
    wurzeln_pruefen(&datei(wurzeln, programme), &beispiel())
}

const WURZEL: &str = r"C:\heim\beispiel\Projekte";
const PROGRAMM: &str = r"C:\heim\beispiel\Programme\harness";

#[test]
fn stage_10_equal_below_and_above_refuse_a_sibling_passes() {
    for (programm, wie) in [
        (r"C:\heim\beispiel\Projekte", "equal"),
        (r"c:\HEIM\Beispiel\projekte", "equal in another spelling"),
        (r"C:\heim\beispiel\Projekte\werkzeug", "below"),
        (
            r"C:\HEIM\beispiel\projekte\Werkzeug\bin",
            "below in another spelling",
        ),
        (r"C:\heim\beispiel", "above"),
        (r"C:\heim", "above, two levels"),
    ] {
        assert_eq!(
            stufen_10_11(&[WURZEL], &[programm]),
            Err(DateisystemFehler::Ueberlappt),
            "{wie}: {programm}"
        );
    }
    // a program folder in the second place against the second root
    assert_eq!(
        stufen_10_11(
            &[r"C:\heim\a", WURZEL],
            &[PROGRAMM, r"C:\heim\beispiel\Projekte\x"]
        ),
        Err(DateisystemFehler::Ueberlappt)
    );
    // counter probes: siblings and a common parent only
    for programm in [
        r"C:\heim\beispiel\Projekte2",
        r"C:\heim\beispiel\Projekt",
        r"C:\heim\beispiel\Projekte.alt\werkzeug",
        PROGRAMM,
        r"D:\heim\beispiel\Projekte",
    ] {
        assert_eq!(stufen_10_11(&[WURZEL], &[programm]), Ok(()), "{programm}");
    }
}

#[test]
fn stage_11_equal_and_above_a_protected_folder_refuse_below_passes() {
    for (pfad, wie) in [
        (r"C:\Users\beispiel", "the profile"),
        (r"c:\users\BEISPIEL", "the profile in another spelling"),
        (r"C:\Users", "above the profile"),
        (r"C:\Windows", "the Windows folder"),
        (r"C:\WINDOWS", "the Windows folder in another spelling"),
        (r"C:\Program Files", "Program Files"),
        (r"c:\program files", "Program Files in another spelling"),
    ] {
        // as a project root and as a program folder
        assert_eq!(
            stufen_10_11(&[pfad], &[PROGRAMM]),
            Err(DateisystemFehler::Geschuetzt),
            "root, {wie}: {pfad}"
        );
        assert_eq!(
            stufen_10_11(&[WURZEL], &[pfad]),
            Err(DateisystemFehler::Geschuetzt),
            "program, {wie}: {pfad}"
        );
    }
    // counter probes: below a protected folder, and siblings
    for pfad in [
        r"C:\Users\beispiel\Projekte",
        r"C:\Users\beispiel2",
        r"C:\Users2",
        r"C:\Windows\System32",
        r"C:\Windows.alt",
        r"C:\Program Files\werkbank",
        r"C:\Program Files (x86)",
        r"D:\Users\beispiel",
    ] {
        assert_eq!(stufen_10_11(&[pfad], &[PROGRAMM]), Ok(()), "root {pfad}");
        assert_eq!(stufen_10_11(&[WURZEL], &[pfad]), Ok(()), "program {pfad}");
    }
}

#[test]
fn stage_10_comes_before_stage_11() {
    // the program folder is the profile (11) and lies above the root (10): 10 wins
    assert_eq!(
        stufen_10_11(&[r"C:\Users\beispiel\Projekte"], &[r"C:\Users\beispiel"]),
        Err(DateisystemFehler::Ueberlappt)
    );
}

#[test]
fn a_protected_folder_with_a_backslash_at_its_end_counts_alike() {
    let mut w = beispiel();
    w.namen.profilordner = r"C:\Users\beispiel\".to_owned();
    w.endpfade.profilordner = r"C:\Users\beispiel\".to_owned();
    let d = datei(&[r"C:\Users\beispiel"], &[PROGRAMM]);
    assert_eq!(wurzeln_pruefen(&d, &w), Err(DateisystemFehler::Geschuetzt));
    let d = datei(&[r"C:\Users"], &[PROGRAMM]);
    assert_eq!(wurzeln_pruefen(&d, &w), Err(DateisystemFehler::Geschuetzt));
}

/// Stage 11 with a redirected profile: a root equal to the final path of the profile, or above it, is refused, in any
/// spelling; the named path still counts.
#[test]
fn stage_11_refuses_the_final_path_of_a_redirected_profile() {
    for (pfad, wie, nur_endpfad) in [
        (PROFIL_ECHT, "the final path", true),
        (
            r"d:\PROFILE\Beispiel",
            "the final path in another spelling",
            true,
        ),
        (r"D:\Profile", "above the final path", true),
        (r"C:\Users\beispiel", "the named path", false),
    ] {
        let d = datei(&[pfad], &[PROGRAMM]);
        assert_eq!(
            wurzeln_pruefen(&d, &umgelenkt()),
            Err(DateisystemFehler::Geschuetzt),
            "{wie}: {pfad}"
        );
        if nur_endpfad {
            // without the final path the same root would pass: the second form is what refuses it
            assert_eq!(wurzeln_pruefen(&d, &beispiel()), Ok(()), "{wie}: {pfad}");
        }
    }
    // a program folder at the final path is refused as well
    let d = datei(&[WURZEL], &[PROFIL_ECHT]);
    assert_eq!(
        wurzeln_pruefen(&d, &umgelenkt()),
        Err(DateisystemFehler::Geschuetzt)
    );
}

/// The counter probe: a root below the final path of the profile, or beside it, passes.
#[test]
fn stage_11_passes_a_root_below_or_beside_the_final_path() {
    for pfad in [
        r"D:\Profile\beispiel\Projekte",
        r"D:\Profile\beispiel2",
        r"D:\Profile2",
        r"E:\Profile\beispiel",
    ] {
        let d = datei(&[pfad], &[PROGRAMM]);
        assert_eq!(wurzeln_pruefen(&d, &umgelenkt()), Ok(()), "{pfad}");
    }
}

/// Every protected folder counts in its final form, not only the profile.
#[test]
fn stage_11_checks_the_final_path_of_every_protected_folder() {
    for feld in 0..3 {
        let mut w = beispiel();
        let ziel = match feld {
            0 => &mut w.endpfade.profilordner,
            1 => &mut w.endpfade.windows_ordner,
            _ => &mut w.endpfade.programme_ordner,
        };
        *ziel = r"E:\umgelenkt".to_owned();
        let d = datei(&[r"E:\umgelenkt"], &[PROGRAMM]);
        assert_eq!(
            wurzeln_pruefen(&d, &w),
            Err(DateisystemFehler::Geschuetzt),
            "field {feld}"
        );
        assert_eq!(wurzeln_pruefen(&d, &beispiel()), Ok(()), "field {feld}");
    }
}

#[test]
fn below_is_a_whole_segment() {
    assert!(liegt_unter(r"C:\a\b", r"C:\a"));
    assert!(liegt_unter(r"C:\A\b", r"c:\a\"));
    assert!(!liegt_unter(r"C:\a", r"C:\a"));
    assert!(!liegt_unter(r"C:\ab", r"C:\a"));
    assert!(!liegt_unter(r"C:\a", r"C:\a\b"));
    assert!(!liegt_unter(r"C:\a.b\c", r"C:\a"));
    assert!(liegt_unter(r"C:\Straße\x", r"C:\STRAßE"));
    assert!(liegt_unter("C:\\\u{212a}\\x", r"C:\k"));
}

#[test]
fn stages_10_and_11_need_no_file_system() {
    let fs = Dateisystem::default();
    let d = datei(&[r"C:\Users"], &[PROGRAMM]);
    assert_eq!(
        dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
        Err(DateisystemFehler::Geschuetzt)
    );
    assert!(fs.spur.borrow().is_empty(), "no folder was opened");
}

#[test]
fn stage_12_a_missing_folder_in_either_list() {
    for fehlt in [WURZEL, PROGRAMM] {
        let fs = Dateisystem {
            fehlt: vec![fehlt],
            ..Dateisystem::default()
        };
        let d = datei(&[WURZEL], &[PROGRAMM]);
        assert_eq!(
            dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
            Err(DateisystemFehler::Fehlt),
            "{fehlt}"
        );
        assert!(
            fs.spur.borrow().iter().all(|s| s.starts_with("oeffnen")),
            "no handle is checked before every folder is open"
        );
    }
}

#[test]
fn stage_12_comes_before_stage_13_over_all_paths() {
    // the first path is redirected, the last one is missing: 12 wins
    let fs = Dateisystem {
        umgelenkt: vec![WURZEL],
        fehlt: vec![PROGRAMM],
        ..Dateisystem::default()
    };
    let d = datei(&[WURZEL], &[PROGRAMM]);
    assert_eq!(
        dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
        Err(DateisystemFehler::Fehlt)
    );
}

#[test]
fn stage_13_a_redirected_folder_in_either_list() {
    for umgelenkt in [WURZEL, PROGRAMM] {
        let fs = Dateisystem {
            umgelenkt: vec![umgelenkt],
            ..Dateisystem::default()
        };
        let d = datei(&[WURZEL], &[PROGRAMM]);
        assert_eq!(
            dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
            Err(DateisystemFehler::Umgelenkt),
            "{umgelenkt}"
        );
    }
}

/// A redirection the open of stage 12 sees already (a junction a standard account may not follow) is a redirection, in either
/// list, and no stage 13 check runs for it.
#[test]
fn stage_13_a_redirection_seen_by_the_open() {
    for umgelenkt in [WURZEL, PROGRAMM] {
        let fs = Dateisystem {
            umgelenkt_offen: vec![umgelenkt],
            ..Dateisystem::default()
        };
        let d = datei(&[WURZEL], &[PROGRAMM]);
        assert_eq!(
            dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
            Err(DateisystemFehler::Umgelenkt),
            "{umgelenkt}"
        );
        assert_eq!(
            *fs.spur.borrow(),
            vec![format!("oeffnen {WURZEL}"), format!("oeffnen {PROGRAMM}")],
            "{umgelenkt}"
        );
    }
}

/// A redirection the open sees on the first path does not hide a missing folder after it: stage 12 still comes first.
#[test]
fn stage_12_comes_before_a_redirection_seen_by_the_open() {
    let fs = Dateisystem {
        umgelenkt_offen: vec![WURZEL],
        fehlt: vec![PROGRAMM],
        ..Dateisystem::default()
    };
    let d = datei(&[WURZEL], &[PROGRAMM]);
    assert_eq!(
        dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
        Err(DateisystemFehler::Fehlt)
    );
}

#[test]
fn another_failure_of_the_system_refuses_too() {
    let fs = Dateisystem {
        system: vec![PROGRAMM],
        ..Dateisystem::default()
    };
    let d = datei(&[WURZEL], &[PROGRAMM]);
    assert_eq!(
        dateisystem_pruefen(&d, &beispiel(), &fs).map(|_| ()),
        Err(DateisystemFehler::System)
    );
}

#[test]
fn the_codes_and_stage_numbers_of_stages_10_to_13() {
    for (f, stufe, code) in [
        (
            DateisystemFehler::Ueberlappt,
            Some(10),
            Some("einschluss.pfad_ueberlappt"),
        ),
        (
            DateisystemFehler::Geschuetzt,
            Some(11),
            Some("einschluss.pfad_geschuetzt"),
        ),
        (
            DateisystemFehler::Fehlt,
            Some(12),
            Some("einschluss.pfad_fehlt"),
        ),
        (
            DateisystemFehler::Umgelenkt,
            Some(13),
            Some("einschluss.pfad_umgelenkt"),
        ),
        (DateisystemFehler::System, None, None),
    ] {
        assert_eq!(f.stufe(), stufe, "{f:?}");
        assert_eq!(f.code(), code, "{f:?}");
        if let Some(c) = code {
            assert_eq!(f.to_string(), c);
        }
    }
}

#[test]
fn the_codes_and_the_stage_numbers_are_those_of_the_contract() {
    let tabelle = [
        (KonfigFehler::ZuGross, 1, "einschluss.zu_gross"),
        (KonfigFehler::JsonUngueltig, 2, "einschluss.json_ungueltig"),
        (
            KonfigFehler::SchluesselUnbekannt,
            3,
            "einschluss.schluessel_unbekannt",
        ),
        (
            KonfigFehler::SchluesselFehlt,
            4,
            "einschluss.schluessel_fehlt",
        ),
        (KonfigFehler::TypFalsch, 5, "einschluss.typ_falsch"),
        (
            KonfigFehler::FassungUnbekannt,
            6,
            "einschluss.fassung_unbekannt",
        ),
        (KonfigFehler::ListeGrenze, 7, "einschluss.liste_grenze"),
        (KonfigFehler::PfadForm, 8, "einschluss.pfad_form"),
        (
            KonfigFehler::ShellUnbekannt,
            9,
            "einschluss.shell_unbekannt",
        ),
    ];
    for (fehler, stufe, code) in tabelle {
        assert_eq!(fehler.stufe(), stufe, "{code}");
        assert_eq!(fehler.code(), code);
        assert_eq!(fehler.to_string(), code);
    }
}

#[test]
fn stage_1_is_the_size_and_comes_before_the_syntax() {
    // 4096 bytes pass (white space is allowed), 4097 do not; the oversize text is no JSON either
    let blanks = " ".repeat(GROESSE_MAX - GUT.len());
    assert!(lesen_text(&format!("{GUT}{blanks}")).is_ok());
    assert_eq!(
        lesen_text(&format!("{GUT}{blanks} ")),
        Err(KonfigFehler::ZuGross)
    );
    assert_eq!(
        lesen(&vec![b'x'; GROESSE_MAX + 1]),
        Err(KonfigFehler::ZuGross)
    );
}

#[test]
fn stage_2_json_that_is_not_one_object() {
    let bom = [&[0xEF, 0xBB, 0xBF][..], GUT.as_bytes()].concat();
    let schlecht: [&[u8]; 12] = [
        b"",
        b"   ",
        b"[]",
        b"\"text\"",
        b"1",
        b"null",
        b"{",
        b"{\"fassung\":1,}",
        b"\xff\xfe",
        &bom,
        // text after the object
        b"{} {}",
        // a key twice, at the top and in the shell
        b"{\"shell\":\"powershell\",\"shell\":\"powershell\"}",
    ];
    for bytes in schlecht {
        assert_eq!(
            lesen(bytes),
            Err(KonfigFehler::JsonUngueltig),
            "{:?}",
            String::from_utf8_lossy(bytes)
        );
    }
    // counter test: white space around the object is no fault
    assert!(lesen_text(&format!(" \n{GUT}\n")).is_ok());
}

#[test]
fn stage_3_unknown_key_comes_before_a_missing_key() {
    for schluessel in ["modellweg_port", "sid", "Fassung", "port", ""] {
        assert_eq!(
            lesen_text(&format!("{{\"{schluessel}\":1}}")),
            Err(KonfigFehler::SchluesselUnbekannt),
            "{schluessel}"
        );
    }
    // an unknown key next to a good file; the three other keys are missing here as well, and stage 3 wins
    let mehr = GUT.replace('{', "{\"sid\":\"S-1-15-2-1\",");
    assert_eq!(lesen_text(&mehr), Err(KonfigFehler::SchluesselUnbekannt));
    // counter test: the four keys alone pass
    assert!(lesen_text(GUT).is_ok());
}

#[test]
fn stage_4_each_required_key_is_missing_once() {
    for fehlt in ["fassung", "projektwurzeln", "programmordner", "shell"] {
        let ohne: Vec<String> = [
            ("fassung", "1"),
            ("projektwurzeln", r#"["C:\\Projekte"]"#),
            ("programmordner", r#"["C:\\Programme"]"#),
            ("shell", r#""powershell""#),
        ]
        .iter()
        .filter(|(n, _)| *n != fehlt)
        .map(|(n, w)| format!("\"{n}\":{w}"))
        .collect();
        assert_eq!(
            lesen_text(&format!("{{{}}}", ohne.join(","))),
            Err(KonfigFehler::SchluesselFehlt),
            "{fehlt}"
        );
    }
    assert_eq!(lesen_text("{}"), Err(KonfigFehler::SchluesselFehlt));
}

#[test]
fn stage_5_each_wrong_type_and_it_comes_before_stage_6() {
    let schlecht = [
        ("fassung", "\"1\""),
        ("fassung", "1.0"),
        ("fassung", "true"),
        ("fassung", "null"),
        ("fassung", "[1]"),
        ("projektwurzeln", "\"C:\\\\Projekte\""),
        ("projektwurzeln", "null"),
        ("projektwurzeln", "{}"),
        ("projektwurzeln", "[1]"),
        ("projektwurzeln", "[null]"),
        ("projektwurzeln", "[[\"C:\\\\Projekte\"]]"),
        ("programmordner", "\"C:\\\\Programme\""),
        ("programmordner", "[true]"),
        ("shell", "1"),
        ("shell", "null"),
        ("shell", "[\"powershell\"]"),
        ("shell", "false"),
    ];
    for (schluessel, roh) in schlecht {
        assert_eq!(
            lesen_text(&mit(schluessel, roh)),
            Err(KonfigFehler::TypFalsch),
            "{schluessel}: {roh}"
        );
    }
    // the type is checked before the value: fassung 2 and a wrong type elsewhere is stage 5
    let beides = mit("shell", "1").replace("\"fassung\":1", "\"fassung\":2");
    assert_eq!(lesen_text(&beides), Err(KonfigFehler::TypFalsch));
    // counter test: the right types pass
    assert!(lesen_text(&mit("shell", "\"powershell\"")).is_ok());
}

#[test]
fn stage_6_an_integer_that_is_not_one() {
    for fassung in ["0", "2", "10", "-1", "-0", "99999999999999999999999999"] {
        assert_eq!(
            lesen_text(&mit("fassung", fassung)),
            Err(KonfigFehler::FassungUnbekannt),
            "{fassung}"
        );
    }
    assert!(lesen_text(&mit("fassung", "1")).is_ok());
    // stage 6 comes before stage 7 and later: version 2 with an empty list
    let spaeter = mit("fassung", "2").replace(r#"["C:\\Projekte"]"#, "[]");
    assert_eq!(lesen_text(&spaeter), Err(KonfigFehler::FassungUnbekannt));
}

#[test]
fn stage_7_list_limits_for_both_lists() {
    let pfade = |n: usize| -> String {
        let eintraege: Vec<String> = (0..n).map(|i| format!("\"C:\\\\p{i}\"")).collect();
        format!("[{}]", eintraege.join(","))
    };
    for schluessel in ["projektwurzeln", "programmordner"] {
        assert_eq!(
            lesen_text(&mit(schluessel, "[]")),
            Err(KonfigFehler::ListeGrenze),
            "{schluessel}: empty"
        );
        assert_eq!(
            lesen_text(&mit(schluessel, &pfade(LISTE_MAX + 1))),
            Err(KonfigFehler::ListeGrenze),
            "{schluessel}: 17"
        );
        assert!(
            lesen_text(&mit(schluessel, &pfade(LISTE_MAX))).is_ok(),
            "{schluessel}: 16"
        );
        assert!(
            lesen_text(&mit(schluessel, &pfade(1))).is_ok(),
            "{schluessel}: 1"
        );
        // an entry twice, also in another case
        for doppelt in [
            r#"["C:\\a","C:\\a"]"#,
            r#"["C:\\a","c:\\A"]"#,
            r#"["C:\\a","C:\\b","C:\\A"]"#,
            r#"["C:\\Users\\\u00c4","C:\\Users\\\u00e4"]"#,
        ] {
            assert_eq!(
                lesen_text(&mit(schluessel, doppelt)),
                Err(KonfigFehler::ListeGrenze),
                "{schluessel}: {doppelt}"
            );
        }
        // counter test: two different entries; and a path in both lists is no fault of stage 7 (stage 10 has it)
        assert!(lesen_text(&mit(schluessel, r#"["C:\\a","C:\\b"]"#)).is_ok());
    }
    let beide =
        mit("projektwurzeln", r#"["C:\\a"]"#).replace(r#"["C:\\Programme"]"#, r#"["C:\\a"]"#);
    assert!(lesen_text(&beide).is_ok());
    // stage 7 comes before stage 8: a list with an entry twice and a bad path
    assert_eq!(
        lesen_text(&mit("projektwurzeln", r#"["relativ","relativ"]"#)),
        Err(KonfigFehler::ListeGrenze)
    );
}

#[test]
fn stage_8_a_bad_path_in_either_list_and_it_comes_before_stage_9() {
    for schluessel in ["projektwurzeln", "programmordner"] {
        for pfad in [
            "relativ",
            "C:\\",
            "\\\\server\\share",
            "C:\\a\\",
            "C:\\a\\CON",
        ] {
            let roh = format!("[\"C:\\\\gut\",{}]", json_text(pfad));
            assert_eq!(
                lesen_text(&mit(schluessel, &roh)),
                Err(KonfigFehler::PfadForm),
                "{schluessel}: {pfad}"
            );
        }
    }
    let beides = mit("shell", "\"bash\"").replace(r#"["C:\\Projekte"]"#, r#"["/posix"]"#);
    assert_eq!(lesen_text(&beides), Err(KonfigFehler::PfadForm));
}

#[test]
fn stage_9_only_powershell() {
    for shell in ["bash", "PowerShell", "powershell ", "pwsh", "cmd", ""] {
        assert_eq!(
            lesen_text(&mit("shell", &json_text(shell))),
            Err(KonfigFehler::ShellUnbekannt),
            "{shell:?}"
        );
    }
    assert!(lesen_text(&mit("shell", "\"powershell\"")).is_ok());
}

/// A string as JSON text.
fn json_text(text: &str) -> String {
    let mut aus = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => aus.push_str("\\\""),
            '\\' => aus.push_str("\\\\"),
            c => aus.push(c),
        }
    }
    aus.push('"');
    aus
}
