//! `normalisiere_zeichen`: Kleinschreibung, Ziffern zu 0, einfacher Leerraum, ohne Code-Blöcke.

use super::NGRAMM_MAX_ZEICHEN;
use crate::python::text::{casefold_zeichen, ist_dezimal, ist_leerraum};

const ZAUN: &str = "```";

/// Wie `re.sub(r"```.*?(?:```|\Z)", " ", text, flags=re.S)`: ein offener Block reicht bis zum Ende.
fn code_bloecke_ersetzen(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(anfang) = rest.find(ZAUN) {
        aus.push_str(&rest[..anfang]);
        aus.push(' ');
        let hinter = &rest[anfang + ZAUN.len()..];
        rest = match hinter.find(ZAUN) {
            Some(ende) => &hinter[ende + ZAUN.len()..],
            None => "",
        };
    }
    aus.push_str(rest);
    aus
}

pub fn normalisiere_zeichen(text: &str) -> String {
    let ohne_code = if text.contains(ZAUN) {
        code_bloecke_ersetzen(text)
    } else {
        text.to_owned()
    };
    let mut gefaltet = String::with_capacity(ohne_code.len());
    for zeichen in ohne_code.chars() {
        casefold_zeichen(zeichen, &mut gefaltet);
    }
    let mut aus = String::with_capacity(gefaltet.len().min(NGRAMM_MAX_ZEICHEN * 4));
    let mut anzahl = 0;
    let mut wartend = false;
    for wort in gefaltet.split(ist_leerraum).filter(|w| !w.is_empty()) {
        if wartend {
            aus.push(' ');
            anzahl += 1;
        }
        wartend = true;
        for zeichen in wort.chars() {
            if anzahl >= NGRAMM_MAX_ZEICHEN {
                break;
            }
            aus.push(if ist_dezimal(zeichen) { '0' } else { zeichen });
            anzahl += 1;
        }
        if anzahl >= NGRAMM_MAX_ZEICHEN {
            break;
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faltet_leerraum_ziffern_und_code() {
        assert_eq!(normalisiere_zeichen("  Ab\t\n12  Straße "), "ab 00 strasse");
        assert_eq!(normalisiere_zeichen("a ```x\ny``` b"), "a b");
        assert_eq!(normalisiere_zeichen("a ```ungeschlossen"), "a");
        assert_eq!(normalisiere_zeichen("a````b"), "a");
        assert_eq!(normalisiere_zeichen("a `````` b"), "a b");
        assert_eq!(normalisiere_zeichen("٣ ߁ ³"), "0 0 ³");
        assert_eq!(normalisiere_zeichen(""), "");
    }

    #[test]
    fn kuerzt_nach_codepunkten() {
        let text = "ä".repeat(1600);
        assert_eq!(normalisiere_zeichen(&text).chars().count(), 1500);
        let text = "a ".repeat(1000);
        let aus = normalisiere_zeichen(&text);
        assert_eq!(aus.chars().count(), 1500);
        assert!(aus.ends_with(' '));
    }
}
