//! The test vector of the contract (`rust/spec/windows-einschluss/fallregel.txt`): every line with a key has the form of a
//! Windows path, every refused line has not.

const VEKTOR: &str = include_str!("../../../spec/windows-einschluss/fallregel.txt");

/// The text of the field `name` of a line of the vector: a JSON string with the escapes the generator writes (`\\`, `\"`
/// and `\uXXXX`, surrogate pairs included).
fn feld(zeile: &str, name: &str) -> Option<String> {
    let start = zeile.find(&format!("\"{name}\": \""))? + name.len() + 5;
    let mut einheiten: Vec<u16> = Vec::new();
    let mut zeichen = zeile[start..].chars();
    loop {
        match zeichen.next()? {
            '"' => return String::from_utf16(&einheiten).ok(),
            '\\' => match zeichen.next()? {
                'u' => {
                    let hex: String = zeichen.by_ref().take(4).collect();
                    einheiten.push(u16::from_str_radix(&hex, 16).ok()?);
                }
                '\\' => einheiten.push(u16::from(b'\\')),
                '"' => einheiten.push(u16::from(b'"')),
                _ => return None,
            },
            c => {
                let mut puffer = [0_u16; 2];
                einheiten.extend_from_slice(c.encode_utf16(&mut puffer));
            }
        }
    }
}

#[test]
fn every_line_of_the_vector() {
    let (mut mit, mut ohne) = (0, 0);
    for (nr, zeile) in VEKTOR.lines().enumerate() {
        let pfad = feld(zeile, "pfad").unwrap_or_else(|| panic!("line {}: pfad", nr + 1));
        if feld(zeile, "schluessel").is_some() {
            assert!(
                winpfad::ist_windows_pfad(&pfad),
                "line {}: {pfad:?}",
                nr + 1
            );
            mit += 1;
        } else {
            assert_eq!(
                feld(zeile, "erwartet").as_deref(),
                Some("abgelehnt"),
                "line {}",
                nr + 1
            );
            assert!(
                !winpfad::ist_windows_pfad(&pfad),
                "line {}: {pfad:?}",
                nr + 1
            );
            ohne += 1;
        }
    }
    assert_eq!((mit, ohne), (22, 16), "the lines of the vector");
}

#[test]
fn the_reader_of_the_vector() {
    assert_eq!(
        feld(r#"{"pfad": "C:\\a\u00dc\ud801\udc00\"", "x": "y"}"#, "pfad").as_deref(),
        Some("C:\\a\u{dc}\u{10400}\"")
    );
    assert_eq!(feld(r#"{"pfad": "a"}"#, "x"), None);
    assert_eq!(feld(r#"{"pfad": "a\q"}"#, "pfad"), None);
}
