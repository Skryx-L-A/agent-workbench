//! Outside tests of the enclosure file under Windows: the cases of the form `konfig` of the contract
//! (`rust/spec/windows-einschluss`) and the order of the stages 1 to 9. The rule for a Windows path itself has its
//! tests in the crate `winpfad`, its one place.
//!
//! The reader is pure, so all of this runs on every host.

use std::fs;
use std::path::{Path, PathBuf};

use einschluss::konfig_windows::{
    DateisystemOffen, Einschlussdatei, FASSUNG, GROESSE_MAX, KonfigFehler, LISTE_MAX, Shell,
    dateisystem_pruefen, lesen,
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

/// The stages 10 to 13 of the contract: not built, so the reader of stages 1 to 9 must pass these cases.
const STUFEN_OFFEN: [&str; 4] = [
    "einschluss.pfad_ueberlappt",
    "einschluss.pfad_geschuetzt",
    "einschluss.pfad_fehlt",
    "einschluss.pfad_umgelenkt",
];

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
    let (mut gesamt, mut gebaut_fehler, mut gebaut_gueltig, mut offen) = (0, 0, 0, 0);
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
                Ok(datei) => {
                    gebaut_gueltig += 1;
                    // valid for stages 1 to 9; stages 10 to 13 are not built and refuse
                    if dateisystem_pruefen(&datei) != Err(DateisystemOffen) {
                        fehlschlaege.push(format!("{name}: stages 10 to 13 did not refuse"));
                    }
                }
                Err(f) => fehlschlaege.push(format!("{name}: rejected with {f}, expected valid")),
            },
            (Some(Wert::Bool(false)), Some(code)) if STUFEN_OFFEN.contains(&code) => {
                // the violation lies in stages 10 to 13: the reader passes the file and the unbuilt stages refuse it
                match ergebnis {
                    Ok(datei) if dateisystem_pruefen(&datei) == Err(DateisystemOffen) => {
                        offen += 1;
                    }
                    Ok(_) => fehlschlaege.push(format!("{name}: stages 10 to 13 did not refuse")),
                    Err(f) => fehlschlaege.push(format!(
                        "{name}: rejected with {f}, expected {code} (stages 10 to 13 are open)"
                    )),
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
        "enclosure file: {gesamt} cases of the form konfig: {} built (stages 1 to 9: {gebaut_fehler} with a code, {gebaut_gueltig} valid), {offen} refused by the unbuilt stages 10 to 13",
        gebaut_fehler + gebaut_gueltig
    );
    assert!(gesamt > 0, "no case of the form konfig");
    assert_eq!(gesamt, gebaut_fehler + gebaut_gueltig + offen);
    assert!(
        fehlschlaege.is_empty(),
        "{} of {gesamt} cases failed:\n{}",
        fehlschlaege.len(),
        fehlschlaege.join("\n")
    );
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
fn a_good_file_gives_its_four_fields_and_stages_10_to_13_refuse_it() {
    let datei = lesen_text(GUT).expect("good file");
    assert_eq!(datei.fassung, FASSUNG);
    assert_eq!(datei.projektwurzeln, ["C:\\Users\\beispiel\\Projekte"]);
    assert_eq!(
        datei.programmordner,
        ["C:\\Users\\beispiel\\AppData\\Local\\Programs\\werkbank-harness"]
    );
    assert_eq!(datei.shell, Shell::Powershell);
    assert_eq!(dateisystem_pruefen(&datei), Err(DateisystemOffen));
    assert_eq!(
        DateisystemOffen.to_string(),
        "stages 10 to 13 of the enclosure file are not built"
    );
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
