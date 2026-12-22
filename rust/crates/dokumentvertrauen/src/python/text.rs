//! Textverhalten von CPython: `casefold`, Leerraum, Dezimalziffern und Teilstücke nach Codepunkten.

use super::unicode_tabellen::{CASEFOLD, DEZIMAL, LEERRAUM};

fn im_bereich(tabelle: &[(char, char)], zeichen: char) -> bool {
    tabelle
        .binary_search_by(|&(von, bis)| {
            if zeichen < von {
                std::cmp::Ordering::Greater
            } else if zeichen > bis {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// Wie `str.isspace()` für ein Zeichen (anders als `char::is_whitespace`, etwa U+001C bis U+001F).
pub fn ist_leerraum(zeichen: char) -> bool {
    match zeichen {
        ' ' | '\t'..='\r' => true,
        z if z.is_ascii() => ('\u{1c}'..='\u{1f}').contains(&z),
        z => im_bereich(LEERRAUM, z),
    }
}

/// Wie `str.isdecimal()` für ein Zeichen (Python-`\d`).
pub fn ist_dezimal(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        zeichen.is_ascii_digit()
    } else {
        im_bereich(DEZIMAL, zeichen)
    }
}

/// Hängt `zeichen` nach `str.casefold()` an `ziel` an.
pub fn casefold_zeichen(zeichen: char, ziel: &mut String) {
    if zeichen.is_ascii() {
        ziel.push(zeichen.to_ascii_lowercase());
        return;
    }
    match CASEFOLD.binary_search_by_key(&zeichen, |&(z, _)| z) {
        Ok(i) => ziel.push_str(CASEFOLD[i].1),
        Err(_) => ziel.push(zeichen),
    }
}

/// Wie `text.casefold()`.
pub fn casefold(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for zeichen in text.chars() {
        casefold_zeichen(zeichen, &mut aus);
    }
    aus
}

/// Wie `" ".join(text.split())`: Leerraum-Läufe werden zu einem Leerzeichen, der Rand entfällt.
pub fn leerraum_vereinheitlichen(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for wort in text.split(ist_leerraum).filter(|w| !w.is_empty()) {
        if !aus.is_empty() {
            aus.push(' ');
        }
        aus.push_str(wort);
    }
    aus
}

/// Wie `text.strip()`: entfernt Leerraum an beiden Rändern.
pub fn strip(text: &str) -> &str {
    text.trim_matches(ist_leerraum)
}

/// Wie `text.strip(zeichen)`: entfernt die genannten Zeichen an beiden Rändern.
pub fn strip_zeichen<'a>(text: &'a str, zeichen: &str) -> &'a str {
    text.trim_matches(|z| zeichen.contains(z))
}

/// Wie `text.split()`: Leerraum-Läufe trennen, leere Stücke entfallen.
pub fn teile_leerraum(text: &str) -> impl Iterator<Item = &str> {
    text.split(ist_leerraum).filter(|w| !w.is_empty())
}

/// Zeichen, an denen `str.splitlines()` trennt (außer `\r\n` als ein Umbruch).
fn ist_zeilenumbruch(zeichen: char) -> bool {
    matches!(
        zeichen,
        '\n' | '\r'
            | '\u{b}'
            | '\u{c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Wie `text.splitlines()` ohne Umbruchzeichen.
pub fn zeilen(text: &str) -> Vec<&str> {
    let mut stuecke = Vec::new();
    let mut start = 0;
    let mut zeichen = text.char_indices().peekable();
    while let Some((i, z)) = zeichen.next() {
        if !ist_zeilenumbruch(z) {
            continue;
        }
        stuecke.push(&text[start..i]);
        start = i + z.len_utf8();
        if z == '\r' && zeichen.peek().is_some_and(|&(_, n)| n == '\n') {
            zeichen.next();
            start += 1;
        }
    }
    if start < text.len() {
        stuecke.push(&text[start..]);
    }
    stuecke
}

/// Wie `text[start:]` in Python (negativer Start zählt vom Ende), nach Codepunkten.
pub fn ab_start(text: &str, start: isize) -> &str {
    let anzahl = text.chars().count() as isize;
    let start = if start < 0 {
        (start + anzahl).max(0)
    } else {
        start.min(anzahl)
    };
    match text.char_indices().nth(start as usize) {
        Some((byte, _)) => &text[byte..],
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casefold_ist_mehr_als_kleinschreibung() {
        assert_eq!(casefold("Straße"), "strasse");
        assert_eq!(casefold("ΣΑΣ"), "σασ");
        assert_eq!(casefold("İ"), "i\u{307}");
        assert_eq!(casefold("ſ"), "s");
        assert_eq!(casefold("ǅ"), "ǆ");
    }

    #[test]
    fn leerraum_folgt_python() {
        for z in [
            '\u{1c}', '\u{1f}', '\u{85}', '\u{a0}', '\u{2003}', '\u{3000}', ' ', '\n',
        ] {
            assert!(ist_leerraum(z), "{z:?}");
        }
        for z in ['a', '\u{200b}', '\u{180e}', '_', '0'] {
            assert!(!ist_leerraum(z), "{z:?}");
        }
        assert_eq!(leerraum_vereinheitlichen(" \u{a0}a\t\u{1c}b  c\n"), "a b c");
    }

    #[test]
    fn dezimal_umfasst_fremde_ziffern() {
        assert!(ist_dezimal('٣') && ist_dezimal('߁') && ist_dezimal('7'));
        assert!(!ist_dezimal('³') && !ist_dezimal('½') && !ist_dezimal('a'));
    }

    #[test]
    fn strip_zeilen_und_teilen_folgen_python() {
        assert_eq!(strip(" \u{a0}x y\u{1c}\n"), "x y");
        assert_eq!(strip_zeichen("*_#ab#_*", ".,;:!?()[]\"'*_#"), "ab");
        assert_eq!(
            teile_leerraum(" a\u{3000}b\n").collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert_eq!(
            zeilen("a\r\nb\rc\n\nd\u{2028}e\u{85}"),
            ["a", "b", "c", "", "d", "e"]
        );
        assert_eq!(zeilen("x\n"), ["x"]);
        assert!(zeilen("").is_empty());
        assert_eq!(zeilen("\n"), [""]);
    }

    #[test]
    fn teilstueck_zaehlt_negativ_vom_ende() {
        assert_eq!(ab_start("abcd", 1), "bcd");
        assert_eq!(ab_start("abcd", -1), "d");
        assert_eq!(ab_start("abcd", -9), "abcd");
        assert_eq!(ab_start("abcd", 9), "");
        assert_eq!(ab_start("äö😀x", 2), "😀x");
    }
}
