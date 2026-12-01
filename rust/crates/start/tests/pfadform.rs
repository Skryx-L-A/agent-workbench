//! The path rule of `arbeitsordner` by system: POSIX paths under Linux and macOS, Windows paths under Windows, and a
//! path of the other kind is `start.ordner_ungueltig` on each side (contract `windows-einschluss`, "Windows-Pfad in der
//! Startdatei"; contract 1, OPEN 5).
//!
//! The rule is a value of the reader, so both sides run on every host; only the choice of the system by
//! `Pfadform::dieses_system` depends on the build target.

use std::fmt::Write as _;

use start::{Fehler, Pfadform, lesen_anfrage, lesen_anfrage_nach, lesen_datei, lesen_datei_nach};
use winpfad::ist_windows_pfad;

/// A string as JSON text (the Debug form of Rust has escapes that JSON does not know).
fn json_text(text: &str) -> String {
    let mut aus = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => aus.push_str("\\\""),
            '\\' => aus.push_str("\\\\"),
            c if u32::from(c) < 0x20 || c == '\u{7f}' => {
                let _ = write!(aus, "\\u{:04x}", u32::from(c));
            }
            c => aus.push(c),
        }
    }
    aus.push('"');
    aus
}

fn anfrage(ordner: &str) -> String {
    format!(
        r#"{{"fassung":1,"harness":"claude","modell":"claude-sonnet-5-5","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":{}}}"#,
        json_text(ordner)
    )
}

fn datei(ordner: &str) -> String {
    format!(
        r#"{{"fassung":1,"sitzung":"s1","harness":"claude","modell":"claude-sonnet-5-5","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":{}}}"#,
        json_text(ordner)
    )
}

const POSIX: &str = "/srv/beispiel/projekt";
const WINDOWS: &str = "C:\\Users\\beispiel\\Projekte";

fn nach(form: Pfadform, ordner: &str) -> (Result<(), Fehler>, Result<(), Fehler>) {
    (
        lesen_anfrage_nach(anfrage(ordner).as_bytes(), form).map(|_| ()),
        lesen_datei_nach(datei(ordner).as_bytes(), form).map(|_| ()),
    )
}

#[test]
fn under_the_posix_rule_a_posix_path_passes_and_a_windows_path_does_not() {
    assert_eq!(nach(Pfadform::Posix, POSIX), (Ok(()), Ok(())));
    assert_eq!(
        nach(Pfadform::Posix, WINDOWS),
        (Err(Fehler::OrdnerUngueltig), Err(Fehler::OrdnerUngueltig))
    );
}

#[test]
fn under_the_windows_rule_a_windows_path_passes_and_a_posix_path_does_not() {
    assert_eq!(nach(Pfadform::Windows, WINDOWS), (Ok(()), Ok(())));
    assert_eq!(
        nach(Pfadform::Windows, POSIX),
        (Err(Fehler::OrdnerUngueltig), Err(Fehler::OrdnerUngueltig))
    );
}

#[test]
fn the_error_is_the_code_of_stage_11_with_its_fixed_text() {
    let fehler = lesen_datei_nach(datei(POSIX).as_bytes(), Pfadform::Windows)
        .expect_err("a POSIX path under the Windows rule");
    assert_eq!(fehler.code(), "start.ordner_ungueltig");
    assert_eq!(
        lesen_anfrage_nach(anfrage(WINDOWS).as_bytes(), Pfadform::Posix),
        Err(Fehler::OrdnerUngueltig)
    );
}

#[test]
fn the_windows_side_holds_the_rule_of_the_enclosure_file_and_not_a_copy() {
    // every one of these breaks the Windows rule for a different reason, and every one is refused by the start too
    for schlecht in [
        "C:\\",
        "C:\\a\\",
        "C:\\a\\\\b",
        "C:\\a\\..\\b",
        "C:\\a.",
        "C:\\a ",
        "C:\\a:b",
        "C:\\a*b",
        "C:\\CON",
        "C:\\a\\com1.txt",
        "C:\\COM\u{b9}",
        "C:\\a\\lpt\u{b3}.txt",
        "C:\\",
        "\\\\server\\share",
        "\\\\?\\C:\\a",
        "C:\\a\u{1}",
        "C:\\a\u{80}",
        "C:\\a\u{9f}",
        "C:/a",
        "relativ",
        "",
    ] {
        assert!(!ist_windows_pfad(schlecht), "{schlecht:?}");
        assert_eq!(
            lesen_datei_nach(datei(schlecht).as_bytes(), Pfadform::Windows),
            Err(Fehler::OrdnerUngueltig),
            "{schlecht:?}"
        );
    }
    // counter tests: the good paths of the same shapes pass on both functions
    for gut in [
        "C:\\a",
        "c:\\a\\b",
        "C:\\a b\\.c\\d.e",
        "C:\\CONFIG\\COM10",
        "C:\\Users\\beispiel\\\u{dc}bungen",
    ] {
        assert!(ist_windows_pfad(gut), "{gut:?}");
        assert!(
            lesen_datei_nach(datei(gut).as_bytes(), Pfadform::Windows).is_ok(),
            "{gut:?}"
        );
    }
}

#[test]
fn the_windows_side_has_the_limit_of_1024_bytes() {
    let mit_laenge = |bytes: usize| format!("C:\\{}", "a".repeat(bytes - 3));
    assert!(lesen_datei_nach(datei(&mit_laenge(1024)).as_bytes(), Pfadform::Windows).is_ok());
    assert_eq!(
        lesen_datei_nach(datei(&mit_laenge(1025)).as_bytes(), Pfadform::Windows),
        Err(Fehler::OrdnerUngueltig)
    );
}

#[test]
fn the_posix_side_is_the_rule_of_before() {
    // the shapes of the rule of contract 1 stay as they were: no `//`, no trailing `/`, no dot segments, no controls
    for gut in ["/a", "/a b/\u{e4}/.x/...y", "/a\u{a0}"] {
        assert!(nach(Pfadform::Posix, gut).1.is_ok(), "{gut:?}");
    }
    for schlecht in [
        "", "/", "a/b", "/a/", "/a//b", "/a/./b", "/a/../b", "/a\u{7f}", "/a\u{80}",
    ] {
        assert_eq!(
            nach(Pfadform::Posix, schlecht).1,
            Err(Fehler::OrdnerUngueltig),
            "{schlecht:?}"
        );
    }
    // a segment that the Windows rule refuses is a plain name under the POSIX rule
    for gut in ["/CON", "/a:b", "/a.", "/a ", "/a*b", "/com1.txt"] {
        assert!(nach(Pfadform::Posix, gut).1.is_ok(), "{gut:?}");
        assert!(nach(Pfadform::Windows, gut).1.is_err(), "{gut:?}");
    }
}

#[test]
fn only_the_choice_of_the_system_depends_on_the_build_target() {
    let hier = Pfadform::dieses_system();
    assert_eq!(hier == Pfadform::Windows, cfg!(windows));
    assert_eq!(hier == Pfadform::Posix, !cfg!(windows));
    // the functions without the rule argument are the ones with the rule of this system
    for ordner in [POSIX, WINDOWS, "", "C:\\a:b", "/a//b"] {
        assert_eq!(
            lesen_anfrage(anfrage(ordner).as_bytes()),
            lesen_anfrage_nach(anfrage(ordner).as_bytes(), hier),
            "{ordner:?}"
        );
        assert_eq!(
            lesen_datei(datei(ordner).as_bytes()),
            lesen_datei_nach(datei(ordner).as_bytes(), hier),
            "{ordner:?}"
        );
    }
    // and each side takes its own kind and refuses the other, whatever the system
    let (eigen, fremd) = if cfg!(windows) {
        (WINDOWS, POSIX)
    } else {
        (POSIX, WINDOWS)
    };
    assert!(lesen_datei(datei(eigen).as_bytes()).is_ok());
    assert_eq!(
        lesen_datei(datei(fremd).as_bytes()),
        Err(Fehler::OrdnerUngueltig)
    );
}

#[test]
fn the_other_stages_do_not_depend_on_the_rule() {
    // a wrong type of the path is stage 5 with both rules
    let falsch = r#"{"fassung":1,"harness":"claude","modell":"claude-sonnet-5-5","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":1}"#;
    for form in [Pfadform::Posix, Pfadform::Windows] {
        assert_eq!(
            lesen_anfrage_nach(falsch.as_bytes(), form),
            Err(Fehler::TypFalsch)
        );
    }
}
