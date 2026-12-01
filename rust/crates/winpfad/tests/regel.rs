//! The rule for a Windows path with a counter test for every point of it (moved here from the outside tests of
//! `einschluss::konfig_windows`, which used the rule before it had one place).

use winpfad::{PFAD_MAX, ist_geraet, ist_laufwerkswurzel, ist_windows_pfad, pfad_gleich};

#[test]
fn good_windows_paths() {
    for gut in [
        "C:\\a",
        "c:\\a",
        "Z:\\a",
        "C:\\Users\\beispiel\\Projekte",
        "C:\\Users\\beispiel\\\u{dc}bungen",
        "C:\\a b\\c d",
        "C:\\.versteckt",
        "C:\\a\\...x",
        "C:\\pro.jekt\\a.b.c",
        "C:\\CONFIG\\COM10\\LPT10\\COM\\LPT\\CONS\\AUXX\\NULL",
        "C:\\Programme (x86)\\a-b_c",
        "C:\\a\u{a0}b",
        "C:\\a\u{a1}b",
        "C:\\a\u{ff}",
        "C:\\\u{1f600}",
        "C:\\a'b;c,d=e&f%g^h~i$j#k@l!m[n]o{p}q`r+s",
    ] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
    }
}

#[test]
fn the_drive_comes_first_and_is_one_letter() {
    // counter test of the next lines: the same tail with a good drive
    assert!(ist_windows_pfad("C:\\a"));
    for schlecht in [
        "",
        "a",
        "C",
        "C:",
        "C:a",
        "C:/a",
        "1:\\a",
        "\u{e4}:\\a",
        "\u{ff23}:\\a",
        ":\\a",
        "CC:\\a",
        "C\\a",
        "C;\\a",
        "\\a",
        "\\\\a",
        " C:\\a",
        "C:\\a ",
    ] {
        assert!(!ist_windows_pfad(schlecht), "{schlecht:?}");
    }
}

#[test]
fn the_drive_root_alone_is_not_a_path() {
    assert!(!ist_windows_pfad("C:\\"));
    assert!(!ist_windows_pfad("z:\\"));
    assert!(ist_windows_pfad("C:\\a"));
}

#[test]
fn no_unc_and_no_device_path() {
    for schlecht in [
        "\\\\server\\share",
        "\\\\server\\share\\a",
        "\\\\?\\C:\\a",
        "\\\\.\\C:\\a",
        "\\\\.\\pipe\\x",
        "\\\\?\\UNC\\server\\share",
        "//server/share",
        "//?/C:/a",
    ] {
        assert!(!ist_windows_pfad(schlecht), "{schlecht:?}");
    }
}

#[test]
fn no_empty_segment() {
    for schlecht in ["C:\\\\a", "C:\\a\\\\b", "C:\\a\\", "C:\\a\\b\\", "C:\\\\"] {
        assert!(!ist_windows_pfad(schlecht), "{schlecht:?}");
    }
    assert!(ist_windows_pfad("C:\\a\\b"));
}

#[test]
fn no_dot_segments_and_no_dot_or_space_at_the_end() {
    for schlecht in [
        "C:\\.",
        "C:\\..",
        "C:\\a\\.",
        "C:\\a\\..",
        "C:\\a\\.\\b",
        "C:\\a\\..\\b",
        "C:\\a.",
        "C:\\a..",
        "C:\\a \\b",
        "C:\\a\\b ",
        "C:\\a\\b.",
        "C:\\a\\ ",
        "C:\\ ",
        "C:\\a\\b\t",
    ] {
        assert!(!ist_windows_pfad(schlecht), "{schlecht:?}");
    }
    // counter test: a dot or a space inside or at the start is fine
    for gut in [
        "C:\\a.b",
        "C:\\.a",
        "C:\\a b",
        "C:\\ a",
        "C:\\...a",
        "C:\\a\\..b",
    ] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
    }
}

#[test]
fn no_forbidden_character_in_a_segment() {
    for zeichen in ['<', '>', ':', '"', '/', '|', '?', '*'] {
        for pfad in [
            format!("C:\\a{zeichen}b"),
            format!("C:\\{zeichen}"),
            format!("C:\\a{zeichen}"),
            format!("C:\\{zeichen}a\\b"),
            format!("C:\\a\\b{zeichen}c"),
        ] {
            assert!(!ist_windows_pfad(&pfad), "{pfad:?}");
        }
        // counter test: the same shape with a letter instead
        assert!(ist_windows_pfad("C:\\axb"));
    }
    // a data stream and a second drive colon
    assert!(!ist_windows_pfad("C:\\a:daten"));
    assert!(!ist_windows_pfad("C:\\a\\b:$DATA"));
    assert!(!ist_windows_pfad("C:\\C:\\a"));
}

#[test]
fn no_control_character_in_a_segment() {
    for nummer in (0_u32..=0x1f).chain(0x7f..=0x9f) {
        let zeichen = char::from_u32(nummer).expect("scalar value");
        for pfad in [
            format!("C:\\a{zeichen}b"),
            format!("C:\\{zeichen}a"),
            format!("C:\\a\\b{zeichen}c"),
        ] {
            assert!(!ist_windows_pfad(&pfad), "U+{nummer:04X}");
        }
    }
    // counter test: the first character after the C0 controls, the one before DEL, and the two after the C1 controls (U+00A0
    // and U+00A1) are plain characters of a name
    for nummer in [0x20_u32, 0x21, 0x7e, 0xa0, 0xa1] {
        let zeichen = char::from_u32(nummer).expect("scalar value");
        assert!(
            ist_windows_pfad(&format!("C:\\a{zeichen}b")),
            "U+{nummer:04X}"
        );
    }
}

#[test]
fn no_device_name_in_any_spelling_and_with_or_without_an_extension() {
    let mut namen: Vec<String> = ["con", "prn", "aux", "nul"]
        .iter()
        .map(|n| (*n).to_owned())
        .collect();
    for ziffer in '0'..='9' {
        namen.push(format!("com{ziffer}"));
        namen.push(format!("lpt{ziffer}"));
    }
    for klein in &namen {
        let gross = klein.to_uppercase();
        let gemischt: String = klein
            .chars()
            .enumerate()
            .map(|(i, c)| {
                if i % 2 == 0 {
                    c.to_ascii_uppercase()
                } else {
                    c
                }
            })
            .collect();
        for name in [klein.clone(), gross, gemischt] {
            for pfad in [
                format!("C:\\{name}"),
                format!("C:\\a\\{name}"),
                format!("C:\\{name}\\a"),
                format!("C:\\{name}.txt"),
                format!("C:\\a\\{name}.tar.gz"),
                format!("C:\\{name}.a.b\\c"),
                format!("C:\\{name} .txt"),
                format!("C:\\{name}  .txt"),
                format!("C:\\{name}.x"),
            ] {
                assert!(!ist_windows_pfad(&pfad), "{pfad:?}");
            }
        }
        // counter tests: a longer or a shorter name, a name inside a longer one, and the device after a dot
        for gut in [
            format!("C:\\{klein}x"),
            format!("C:\\x{klein}"),
            format!("C:\\x{klein}.txt"),
            format!("C:\\a.{klein}"),
            format!("C:\\.{klein}"),
            format!("C:\\{klein}x.txt"),
            format!("C:\\_{klein}"),
        ] {
            assert!(ist_windows_pfad(&gut), "{gut:?}");
        }
    }
    // the digits of COM and LPT stop at 9, and a bare COM or LPT is no device
    for gut in [
        "C:\\COM10",
        "C:\\LPT10",
        "C:\\COM",
        "C:\\LPT",
        "C:\\COMA",
        "C:\\LPTX",
        "C:\\CO",
        "C:\\CONN",
        "C:\\PR",
        "C:\\AU",
        "C:\\NU",
        "C:\\COM1a",
        "C:\\COM12.txt",
    ] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
    }
    // the prefix is exact: PRN is no LPT and COM is no LPT
    for gut in ["C:\\CPM1", "C:\\LPM1", "C:\\COT1", "C:\\LOM1"] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
    }
}

#[test]
fn at_most_1024_bytes_of_utf8() {
    let mit_laenge = |bytes: usize| format!("C:\\{}", "a".repeat(bytes - 3));
    assert!(ist_windows_pfad(&mit_laenge(PFAD_MAX)));
    assert!(!ist_windows_pfad(&mit_laenge(PFAD_MAX + 1)));
    assert!(ist_windows_pfad(&mit_laenge(4)));
    // bytes count, not characters: 3 + 510 two-byte characters = 1023 bytes; one letter more is 1024, two are 1025
    let zwei = format!("C:\\{}", "\u{e4}".repeat(510));
    assert_eq!(zwei.len(), 1023);
    assert!(ist_windows_pfad(&zwei));
    assert!(ist_windows_pfad(&format!("{zwei}a")));
    assert!(!ist_windows_pfad(&format!("{zwei}aa")));
    assert!(!ist_windows_pfad(&format!("{zwei}a\u{e4}")));
    assert!(!ist_windows_pfad(&format!("{zwei}\u{e4}\u{e4}")));
    // the length is of the whole path, not of a segment
    let lang = format!("C:\\{}\\{}", "a".repeat(600), "b".repeat(600));
    assert!(!ist_windows_pfad(&lang));
    // a long single segment within the limit is fine
    assert!(ist_windows_pfad(&format!("C:\\{}", "a".repeat(255))));
}

#[test]
fn the_comparison_ignores_case() {
    assert!(pfad_gleich("C:\\Users\\beispiel", "c:\\users\\BEISPIEL"));
    assert!(pfad_gleich("C:\\a", "C:\\a"));
    assert!(pfad_gleich("", ""));
    assert!(pfad_gleich("C:\\\u{c4}", "C:\\\u{e4}"));
    // counter tests: a different letter, a different length, a different separator
    assert!(!pfad_gleich("C:\\a", "C:\\b"));
    assert!(!pfad_gleich("C:\\a", "C:\\a\\"));
    assert!(!pfad_gleich("C:\\a\\b", "C:\\a\\bc"));
    assert!(!pfad_gleich("C:\\a", "D:\\a"));
    assert!(!pfad_gleich("C:\\a", ""));
    assert!(!pfad_gleich("", "C:\\a"));
    assert!(!pfad_gleich("C:\\a\\b", "C:\\a/b"));
    // a character whose upper case is two characters stays as it is and does not match its expansion
    assert!(!pfad_gleich("C:\\\u{df}", "C:\\SS"));
    assert!(pfad_gleich("C:\\\u{df}", "C:\\\u{df}"));
}

// ---- the addendum "eine Stelle der Pfadregel" -------------------------------------------------------------------------

#[test]
fn com_and_lpt_with_a_superscript_digit_are_devices() {
    for ziffer in ['\u{b9}', '\u{b2}', '\u{b3}'] {
        for vorsatz in ["COM", "com", "Com", "LPT", "lpt", "lPt"] {
            let name = format!("{vorsatz}{ziffer}");
            assert!(ist_geraet(&name), "{name:?}");
            for pfad in [
                format!("C:\\{name}"),
                format!("C:\\a\\{name}"),
                format!("C:\\{name}\\a"),
                format!("C:\\{name}.txt"),
                format!("C:\\a\\{name}.tar.gz"),
                format!("C:\\{name} .txt"),
            ] {
                assert!(!ist_windows_pfad(&pfad), "{pfad:?}");
            }
        }
    }
    // the cases of the order of the orchestrator
    assert!(!ist_windows_pfad("C:\\COM\u{b9}"));
    assert!(!ist_windows_pfad("C:\\Users\\beispiel\\lpt\u{b3}.txt"));
    // counter tests: another superscript digit, a second digit, a superscript digit after another prefix or inside a name
    for gut in [
        "C:\\COM\u{2074}",
        "C:\\LPT\u{2070}",
        "C:\\COM\u{b9}\u{b9}",
        "C:\\COM1\u{b9}",
        "C:\\COM\u{b9}x",
        "C:\\CON\u{b9}",
        "C:\\AUX\u{b2}",
        "C:\\x\u{b9}",
        "C:\\a.COM\u{b9}",
        "C:\\CO\u{b9}",
    ] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
    }
}

#[test]
fn the_device_names_alone() {
    for geraet in [
        "CON",
        "con",
        "PRN",
        "AUX",
        "NUL",
        "nul.txt",
        "COM0",
        "com9",
        "LPT1",
        "lpt9.x.y",
        "CON .a",
        "COM\u{b9}",
        "LPT\u{b3}.txt",
        "CONIN$",
        "conin$",
        "CONOUT$",
        "Conout$",
        "CONIN$.txt",
        "conout$ .log",
    ] {
        assert!(ist_geraet(geraet), "{geraet:?}");
    }
    for kein in [
        "",
        "C",
        "CO",
        "CONX",
        "CON1",
        "COM",
        "LPT",
        "COM10",
        "COMX",
        "COM\u{2074}",
        "xCON",
        ".CON",
        "a.CON",
        "PRN\u{b9}",
        "COM 1",
        "NU L",
        "CONIN",
        "CONOUT",
        "CONIN$$",
        "CONOUT$1",
        "xCONIN$",
        "CONERR$",
        "CON$",
        "a.CONIN$",
    ] {
        assert!(!ist_geraet(kein), "{kein:?}");
    }
}

#[test]
fn the_drive_root_by_name_only() {
    for wurzel in ["C:\\", "c:\\", "Z:\\", "a:\\"] {
        assert!(ist_laufwerkswurzel(wurzel), "{wurzel:?}");
        assert!(!ist_windows_pfad(wurzel), "{wurzel:?}");
    }
    for keine in [
        "",
        "C",
        "C:",
        "C:/",
        "C:\\\\",
        "C:\\a",
        "1:\\",
        "\u{e4}:\\",
        "C;\\",
        "CC\\",
        "\\\\?\\C:\\",
        " C:\\",
        "C:\\ ",
        "::\\",
    ] {
        assert!(!ist_laufwerkswurzel(keine), "{keine:?}");
    }
}

#[test]
fn the_comparison_leans_to_equal() {
    // H9: a letter outside ASCII in another case is the same path
    assert!(pfad_gleich("C:\\P\\\u{dc}", "C:\\P\\\u{fc}"));
    assert!(pfad_gleich("C:\\P\\\u{dc}bung", "c:\\p\\\u{fc}BUNG"));
    // equal by the upper case only: final sigma and sigma
    assert!(pfad_gleich("C:\\\u{3c2}", "C:\\\u{3c3}"));
    assert!(pfad_gleich("C:\\\u{3a3}", "C:\\\u{3c2}"));
    // equal by the lower case only: KELVIN SIGN and k, capital sharp s and sharp s
    assert!(pfad_gleich("C:\\\u{212a}", "C:\\k"));
    assert!(pfad_gleich("C:\\\u{212a}", "C:\\K"));
    assert!(pfad_gleich("C:\\\u{1e9e}", "C:\\\u{df}"));
    // outside the BMP: DESERET capital and small long I
    assert!(pfad_gleich("C:\\\u{10400}", "C:\\\u{10428}"));
    // counter tests: other letters stay apart, and a mapping to more than one character is not taken
    assert!(!pfad_gleich("C:\\\u{dc}", "C:\\\u{d6}"));
    assert!(!pfad_gleich("C:\\\u{df}", "C:\\S"));
    assert!(!pfad_gleich("C:\\\u{df}", "C:\\s"));
    assert!(!pfad_gleich("C:\\\u{130}", "C:\\i"));
    assert!(!pfad_gleich("C:\\\u{1f600}", "C:\\\u{1f601}"));
}
