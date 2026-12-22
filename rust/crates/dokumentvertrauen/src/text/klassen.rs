//! Zeichenklassen wie in CPython 3.14: `isalnum`, `isalpha`, `isdigit`, `isupper`, `islower`,
//! `isspace`, `isdecimal` sowie die Kleinschreibung und Fallgleichheit von `re.I`.

use std::sync::LazyLock;

use super::tabellen::{
    ALNUM, ALPHA, GLEICHE_FAELLE, GROSS, KLEIN, KLEIN_ABBILDUNG, MIT_GROSSKLEIN, NICHT_ZUGEWIESEN,
    PRIVAT, TITEL, ZIFFER,
};

/// Bis zu dieser Grenze (ausschließlich) antwortet eine Bitkarte; darüber sucht eine Bereichsliste.
const KARTE: u32 = 0x800;

/// Zeichenmenge aus Bereichen mit schneller Bitkarte für die ersten 2048 Codepunkte.
struct Menge {
    karte: [u64; (KARTE / 64) as usize],
    bereiche: &'static [(char, char)],
}

impl Menge {
    fn neu(bereiche: &'static [(char, char)]) -> Self {
        let mut karte = [0u64; (KARTE / 64) as usize];
        for &(von, bis) in bereiche {
            for cp in (von as u32)..=(bis as u32).min(KARTE - 1) {
                karte[(cp / 64) as usize] |= 1 << (cp % 64);
            }
        }
        Self { karte, bereiche }
    }

    fn enthaelt(&self, zeichen: char) -> bool {
        let cp = zeichen as u32;
        if cp < KARTE {
            return self.karte[(cp / 64) as usize] >> (cp % 64) & 1 == 1;
        }
        im_bereich(self.bereiche, zeichen)
    }
}

pub(crate) fn im_bereich(tabelle: &[(char, char)], zeichen: char) -> bool {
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

macro_rules! menge {
    ($name:ident, $tabelle:expr) => {
        static $name: LazyLock<Menge> = LazyLock::new(|| Menge::neu($tabelle));
    };
}

menge!(M_ALNUM, ALNUM);
menge!(M_ALPHA, ALPHA);
menge!(M_ZIFFER, ZIFFER);
menge!(M_GROSS, GROSS);
menge!(M_KLEIN, KLEIN);

/// Wie `str.isalnum()` für ein Zeichen.
pub fn ist_alnum(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_alphanumeric();
    }
    M_ALNUM.enthaelt(zeichen)
}

/// Python-`\w`: `isalnum` oder `_`.
pub fn ist_wort(zeichen: char) -> bool {
    zeichen == '_' || ist_alnum(zeichen)
}

/// Wie `str.isalpha()` für ein Zeichen.
pub fn ist_alpha(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_alphabetic();
    }
    M_ALPHA.enthaelt(zeichen)
}

/// Wie `str.isdigit()` für ein Zeichen (mehr als `isdecimal`, etwa hochgestellte Ziffern).
pub fn ist_ziffer(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_digit();
    }
    M_ZIFFER.enthaelt(zeichen)
}

/// Wie `str.isupper()` für ein Zeichen.
pub fn ist_gross(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_uppercase();
    }
    M_GROSS.enthaelt(zeichen)
}

/// Wie `str.islower()` für ein Zeichen.
pub fn ist_klein(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_lowercase();
    }
    M_KLEIN.enthaelt(zeichen)
}

/// Titelschreibung ohne Großschreibung (Kategorie Lt).
pub fn ist_titel(zeichen: char) -> bool {
    !zeichen.is_ascii() && im_bereich(TITEL, zeichen)
}

/// Kategorie Cc (Steuerzeichen).
pub fn ist_steuer(zeichen: char) -> bool {
    matches!(zeichen, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// Kategorie Cn (nicht zugewiesen, Unicode 16.0.0).
pub fn ist_nicht_zugewiesen(zeichen: char) -> bool {
    !zeichen.is_ascii() && im_bereich(NICHT_ZUGEWIESEN, zeichen)
}

/// Kategorie Co (privater Gebrauch).
pub fn ist_privat(zeichen: char) -> bool {
    im_bereich(PRIVAT, zeichen)
}

/// Kleinschreibung von `re` (`sre_lower_unicode`): einfache Abbildung, bei Mehrfachfaltung das erste Zeichen.
pub fn klein_re(zeichen: char) -> char {
    if zeichen.is_ascii() {
        return zeichen.to_ascii_lowercase();
    }
    match KLEIN_ABBILDUNG.binary_search_by_key(&zeichen, |&(z, _)| z) {
        Ok(i) => KLEIN_ABBILDUNG[i].1,
        Err(_) => zeichen,
    }
}

/// `_sre.unicode_iscased`: das Zeichen hat eine Groß- oder Kleinform.
pub fn hat_grossklein(zeichen: char) -> bool {
    if zeichen.is_ascii() {
        return zeichen.is_ascii_alphabetic();
    }
    im_bereich(MIT_GROSSKLEIN, zeichen)
}

/// Weitere Formen, die `re.I` mit einem (kleingeschriebenen) Zeichen gleichsetzt.
pub fn gleiche_faelle(klein: char) -> &'static [char] {
    match GLEICHE_FAELLE.binary_search_by_key(&klein, |&(z, _)| z) {
        Ok(i) => GLEICHE_FAELLE[i].1,
        Err(_) => &[],
    }
}

/// Wie `str.isupper()` für einen Text.
pub fn text_ist_gross(text: &str) -> bool {
    let mut mit_grossem = false;
    for z in text.chars() {
        if ist_klein(z) || ist_titel(z) {
            return false;
        }
        mit_grossem |= ist_gross(z);
    }
    mit_grossem
}

/// Wie `str.islower()` für einen Text.
pub fn text_ist_klein(text: &str) -> bool {
    let mut mit_kleinem = false;
    for z in text.chars() {
        if ist_gross(z) || ist_titel(z) {
            return false;
        }
        mit_kleinem |= ist_klein(z);
    }
    mit_kleinem
}

/// Wie `str.isalpha()` für einen Text.
pub fn text_ist_alpha(text: &str) -> bool {
    !text.is_empty() && text.chars().all(ist_alpha)
}

/// Wie `str.isdigit()` für einen Text.
pub fn text_ist_ziffer(text: &str) -> bool {
    !text.is_empty() && text.chars().all(ist_ziffer)
}
