//! Small text helpers shared by the stages: the simple Unicode folding, whole-word search and the lines of a text.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization as _;

/// True for a letter, a digit or `_`: a character that makes a hit part of a longer word.
#[must_use]
pub fn ist_wort(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The simple lower-case mapping of one character, or the character itself when it maps to several.
fn einfach_klein(c: char) -> char {
    let mut klein = c.to_lowercase();
    match (klein.next(), klein.next()) {
        (Some(x), None) => x,
        _ => c,
    }
}

/// One character in simple case folding (Unicode `CaseFolding.txt`, status C and S, as far as the standard library
/// reaches): the lower case of the upper case where both are one character. Characters that fold alike come out equal
/// (`ς` and `σ`, `ſ` and `s`, `µ` and `μ`). Full folding to several characters (`ß` to `ss`) is not part of it. The dotted
/// capital `İ` and the dotless `ı` stay as they are, as in the table.
#[must_use]
pub fn falte_zeichen(c: char) -> char {
    if c == '\u{130}' || c == '\u{131}' {
        return c;
    }
    let mut gross = c.to_uppercase();
    match (gross.next(), gross.next()) {
        (Some(g), None) => einfach_klein(g),
        _ => einfach_klein(c),
    }
}

/// A branch name in the form the branch lock compares (contract 9.1, D4): NFC, then full case folding (the lower case of the upper
/// case, `ß` to `ss`, `ſ` to `s`, the Kelvin sign to `k`). The dotted capital `İ` and the dotless `ı` stay as they are, as in the
/// folding of the block list.
#[must_use]
pub fn zweig_gefaltet(name: &str) -> String {
    name.nfc()
        .flat_map(|c| {
            let gross: Vec<char> = if c == '\u{130}' || c == '\u{131}' {
                vec![c]
            } else {
                c.to_uppercase().collect()
            };
            gross
                .into_iter()
                .flat_map(|g| {
                    if g == '\u{130}' || g == '\u{131}' {
                        vec![g]
                    } else {
                        g.to_lowercase().collect()
                    }
                })
                .collect::<Vec<char>>()
        })
        .collect()
}

/// The text in simple case folding (the tests compare with it; the stages fold through [`vergleichsform`]).
#[cfg(test)]
#[must_use]
pub fn falte(text: &str) -> String {
    text.chars().map(falte_zeichen).collect()
}

/// The content as text: UTF-8 as it stands; UTF-16 with a byte order mark (`FF FE` little endian, `FE FF` big endian) decoded,
/// where a unit that is no character and an odd last byte become U+FFFD; `None` for any other content. The mark itself is not
/// part of the text.
#[must_use]
pub fn als_text(inhalt: &[u8]) -> Option<Cow<'_, str>> {
    if let Ok(text) = std::str::from_utf8(inhalt) {
        return Some(Cow::Borrowed(text));
    }
    let (rest, klein_zuerst) = match inhalt {
        [0xff, 0xfe, rest @ ..] => (rest, true),
        [0xfe, 0xff, rest @ ..] => (rest, false),
        _ => return None,
    };
    let (paare, ungerade) = rest.as_chunks::<2>();
    let einheiten = paare.iter().map(|p| {
        if klein_zuerst {
            u16::from_le_bytes(*p)
        } else {
            u16::from_be_bytes(*p)
        }
    });
    let mut text: String = char::decode_utf16(einheiten)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    if !ungerade.is_empty() {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    Some(Cow::Owned(text))
}

/// Every run of format characters (general category Cf), which the comparison drops (contract 9.4, D2).
static FORMAT: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\p{Cf}+").expect("a fixed pattern compiles"));

/// The text without the characters of no width that the comparison of the block list and of agent files drops: every character
/// of the general category Cf (format), among them the soft hyphen U+00AD, U+200B to U+200F, U+202A to U+202E, U+2060 to U+2069
/// and U+FEFF (D2).
pub(crate) fn ohne_format(text: &str) -> Cow<'_, str> {
    FORMAT.replace_all(text, "")
}

/// Every run of non-spacing marks (general category Mn), which the skeleton form drops.
static MARKEN: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\p{Mn}+").expect("a fixed pattern compiles"));

/// The comment and quote signs that count as white space at the start of a following line (contract 9.4, S3 and D1): the comment
/// signs of rule 2 of 9.6, the doc comments `///`, `//!`, `/**`, `/*!`, and `>`. The longer ones stand first, so that `///` is not
/// taken as `//` and a `/` left over.
const ANFANGSZEICHEN: [&str; 12] = [
    "<!--", "///", "//!", "/**", "/*!", "/*", "//", "--", "#", ";", "*", ">",
];

/// A following line without the white space, comment and quote signs at its start, in any order and number.
fn ohne_anfangszeichen(zeile: &str) -> &str {
    let mut rest = zeile.trim_start();
    while let Some(z) = ANFANGSZEICHEN.iter().find_map(|z| rest.strip_prefix(z)) {
        rest = z.trim_start();
    }
    rest
}

/// A text in the form the block list compares (contract 9.4), with the line each character came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vergleichstext {
    /// The text: per line NFC (or, in the skeleton form, NFD without non-spacing marks), then simple case folding, without
    /// characters of no width. Every run of white space (NBSP included) with at most one line break (LF or CRLF) is one blank; a
    /// run with two or more line breaks is one LF. At the start of a following line the comment and quote signs of
    /// [`ANFANGSZEICHEN`] count as white space. White space at the start and at the end is dropped.
    pub text: String,
    /// Where a line begins: the byte offset in `text` of the first character of that line that is no white space, and the line
    /// number from 1. Ascending in both.
    anfaenge: Vec<(usize, usize)>,
}

impl Vergleichstext {
    /// The line of the character at byte offset `pos`; 1 for a text without one.
    #[must_use]
    pub fn zeile(&self, pos: usize) -> usize {
        let i = self.anfaenge.partition_point(|(p, _)| *p <= pos);
        i.checked_sub(1).map_or(1, |i| self.anfaenge[i].1)
    }
}

/// The compared form of `text` (see [`Vergleichstext`]).
#[must_use]
pub fn vergleichsform(text: &str) -> Vergleichstext {
    form(text, false)
}

/// The skeleton form of `text` (contract 9.4, N1): as [`vergleichsform`], but per line NFD instead of NFC, and every non-spacing
/// mark (Mn) dropped before the folding. `Jürgen`, `Ju\u{308}rgen` and `Jurgen` come out alike.
#[must_use]
pub fn skelettform(text: &str) -> Vergleichstext {
    form(text, true)
}

/// One line in the chosen normal form: NFC, or NFD without non-spacing marks.
fn normalform(zeile: &str, skelett: bool) -> String {
    if skelett {
        let zerlegt: String = zeile.nfd().collect();
        MARKEN.replace_all(&zerlegt, "").into_owned()
    } else {
        zeile.nfc().collect()
    }
}

fn form(text: &str, skelett: bool) -> Vergleichstext {
    let mut aus = Vergleichstext {
        text: String::with_capacity(text.len()),
        anfaenge: Vec::new(),
    };
    // The line breaks in the run of white space before the next character; `None` when there is no such run.
    let mut lauf: Option<usize> = None;
    for (i, zeile) in text.split_inclusive('\n').enumerate() {
        let (zeile, umbruch) = match zeile.strip_suffix('\n') {
            Some(z) => (z, true),
            None => (zeile, false),
        };
        let zeile = zeile.strip_suffix('\r').unwrap_or(zeile);
        // Format characters go first (D2), so that none of them hides a comment sign at the start.
        let zeile = ohne_format(zeile);
        // A following line loses its comment and quote signs at the start; they count as white space (S3).
        let zeile = if i > 0 {
            ohne_anfangszeichen(&zeile)
        } else {
            &zeile
        };
        let mut neu = true;
        let zeile = normalform(zeile, skelett);
        for c in zeile.chars().map(falte_zeichen) {
            if c.is_whitespace() {
                lauf.get_or_insert(0);
                continue;
            }
            if let Some(n) = lauf.take()
                && !aus.text.is_empty()
            {
                aus.text.push(if n >= 2 { '\n' } else { ' ' });
            }
            if neu {
                aus.anfaenge.push((aus.text.len(), i + 1));
                neu = false;
            }
            aus.text.push(c);
        }
        if umbruch {
            lauf = Some(lauf.unwrap_or(0) + 1);
        }
    }
    aus
}

/// The byte offsets of every hit of `nadel` in `heu` with no letter, digit or `_` directly before or after it, in ascending
/// order. An empty `nadel` never hits.
#[cfg(test)]
#[must_use]
pub fn treffer_wort(heu: &str, nadel: &str) -> Vec<usize> {
    if nadel.is_empty() {
        return Vec::new();
    }
    heu.char_indices()
        .map(|(start, _)| start)
        .filter(|&start| {
            if !heu[start..].starts_with(nadel) {
                return false;
            }
            let ende = start + nadel.len();
            let davor = heu[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !ist_wort(c));
            let danach = heu[ende..].chars().next().is_none_or(|c| !ist_wort(c));
            davor && danach
        })
        .collect()
}

/// A search for the bytes `nadel` as a literal, fast also for a long haystack (the engine uses a substring search, not a
/// scan per start position). Every byte is written as `\xHH`, so no byte has a meaning of its own in the pattern.
///
/// # Panics
/// Never: a pattern made of byte escapes always compiles.
#[must_use]
pub fn literal_bytes(nadel: &[u8]) -> regex::bytes::Regex {
    let mut muster = String::from("(?-u)");
    for b in nadel {
        let _ = write!(muster, "\\x{b:02x}");
    }
    regex::bytes::Regex::new(&muster).expect("a pattern of byte escapes compiles")
}

/// The same for bytes: `nadel` is the literal search of a value in ASCII lower case, `heu` the content in ASCII lower case. A
/// byte of 0x80 or more counts as no word character, so that a hit next to it stays a hit (fail closed). An empty `nadel`
/// never hits.
#[cfg(test)]
#[must_use]
pub fn trifft_wort_bytes(heu: &[u8], nadel: &regex::bytes::Regex, laenge: usize) -> bool {
    if laenge == 0 {
        return false;
    }
    let wort = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut von = 0;
    // Each round moves past the start of a hit, so there are at most `heu.len()` rounds; the bound keeps a wrong step from
    // looping for ever.
    for _ in 0..=heu.len() {
        let Some(m) = nadel.find_at(heu, von) else {
            return false;
        };
        let (start, ende) = (m.start(), m.end());
        if (start == 0 || !wort(heu[start - 1])) && (ende == heu.len() || !wort(heu[ende])) {
            return true;
        }
        von = start + 1;
    }
    false
}

/// The lines of a text split at LF, with the line number from 1. A text that ends in LF has a last, empty line.
pub fn zeilen(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split('\n').enumerate().map(|(i, z)| (i + 1, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wortzeichen() {
        for c in ['a', 'Z', '0', '_', 'ä', 'ß', '٣'] {
            assert!(ist_wort(c), "{c}");
        }
        for c in [' ', '-', '.', '/', '\n', '@', '€'] {
            assert!(!ist_wort(c), "{c}");
        }
    }

    #[test]
    fn zweig_faltung() {
        for (roh, gefaltet) in [
            ("MAIN", "main"),
            ("ma\u{17f}ter", "master"),
            ("\u{212a}asse", "kasse"),
            ("ka\u{df}e", "kasse"),
            ("e\u{301}", "\u{e9}"),
            ("\u{130}", "\u{130}"),
            ("\u{131}", "\u{131}"),
            ("\u{ff2d}", "\u{ff4d}"),
        ] {
            assert_eq!(zweig_gefaltet(roh), gefaltet, "{roh}");
        }
    }

    #[test]
    fn faltung_nach_der_tabelle() {
        let gleich = [
            ("ERIKA", "erika"),
            ("Ärger", "ärger"),
            ("ς", "σ"),
            ("Σ", "σ"),
            ("ſ", "s"),
            ("µ", "μ"),
            ("\u{212a}", "k"),
            ("ǅ", "ǆ"),
            ("ẞ", "ß"),
            ("ᾼ", "ᾳ"),
            ("Ꭰ", "ꭰ"),
        ];
        for (a, b) in gleich {
            assert_eq!(falte(a), falte(b), "{a} {b}");
        }
        // The full folding to several characters, the dotted capital and the dotless small letter are not simple foldings.
        assert_ne!(falte("ß"), falte("ss"));
        assert_ne!(falte("İ"), falte("i"));
        assert_ne!(falte("ı"), falte("i"));
        assert_eq!(falte("ı"), "ı");
        assert_eq!(falte("İ"), "İ");
        assert_eq!(falte("ß"), "ß");
        assert_eq!(falte("ŉ"), "ŉ");
        assert_eq!(falte("abc 123 _-"), "abc 123 _-");
        assert_eq!(falte(""), "");
    }

    fn trifft(heu: &str, nadel: &str) -> bool {
        !treffer_wort(heu, nadel).is_empty()
    }

    #[test]
    fn ganzes_wort() {
        assert!(trifft("erika beispiel", "erika beispiel"));
        assert!(trifft("kontakt: erika beispiel.", "erika beispiel"));
        assert!(trifft(
            "x.intern.beispiel.invalid",
            "intern.beispiel.invalid"
        ));
        assert!(trifft(
            "a intern.beispiel.invalid.example",
            "intern.beispiel.invalid"
        ));
        assert!(!trifft("erika beispielhaft", "erika beispiel"));
        assert!(!trifft("xerika beispiel", "erika beispiel"));
        assert!(!trifft(
            "subintern.beispiel.invalid",
            "intern.beispiel.invalid"
        ));
        assert!(!trifft("beispielkunden-liste", "beispielkunde"));
        assert!(!trifft("_erika beispiel", "erika beispiel"));
        assert!(!trifft("erika beispiel_", "erika beispiel"));
        assert!(!trifft("erika beispiel1", "erika beispiel"));
        assert!(!trifft("äerika beispiel", "erika beispiel"));
        assert!(!trifft("erika beispielä", "erika beispiel"));
        assert!(!trifft("abc", ""));
        assert!(!trifft("", "abc"));
        // The first hit fails on the boundary, the second one is good.
        assert!(trifft("xabc abc", "abc"));
        assert!(trifft("abcd abc", "abc"));
        assert!(trifft("ääabc abc", "abc"));
        assert!(!trifft("ääabc äabcä", "abc"));
    }

    #[test]
    fn ganzes_wort_in_bytes() {
        let abc = literal_bytes(b"abc");
        let hit = |heu: &[u8]| trifft_wort_bytes(heu, &abc, 3);
        assert!(hit(b"\x00\x01abc\x00\xff"));
        assert!(hit(b"abc"));
        assert!(hit(b"\xffabc\xff"));
        assert!(hit(b"xabc abc"));
        assert!(hit(b"abcd abc"));
        assert!(!hit(b"xabc"));
        assert!(!hit(b"abcx"));
        assert!(!hit(b"_abc"));
        assert!(!hit(b"abc_"));
        assert!(!hit(b"1abc"));
        assert!(!hit(b"ab"));
        assert!(!hit(b""));
        assert!(!trifft_wort_bytes(b"abc", &abc, 0));
        // Overlapping hits: the first fails on the boundary, the second one does not.
        let aba = literal_bytes(b"aba");
        assert!(!trifft_wort_bytes(b"xababa", &aba, 3));
        assert!(!trifft_wort_bytes(b"ababa ", &aba, 3));
        assert!(!trifft_wort_bytes(b"xaba ababa", &aba, 3));
        assert!(trifft_wort_bytes(b"xaba aba", &aba, 3));
        let punkt = literal_bytes(b"a.c");
        assert!(trifft_wort_bytes(b"a.c", &punkt, 3));
        assert!(!trifft_wort_bytes(b"abc", &punkt, 3));
        let utf8 = literal_bytes("ä".as_bytes());
        assert!(trifft_wort_bytes("x ä y".as_bytes(), &utf8, 2));
    }

    #[test]
    fn zeilen_von_eins() {
        assert_eq!(
            zeilen("a\nb\n").collect::<Vec<_>>(),
            vec![(1, "a"), (2, "b"), (3, "")]
        );
        assert_eq!(zeilen("").collect::<Vec<_>>(), vec![(1, "")]);
        assert_eq!(
            zeilen("a\r\nb").collect::<Vec<_>>(),
            vec![(1, "a\r"), (2, "b")]
        );
    }

    #[test]
    fn text_aus_utf8_und_utf16() {
        assert_eq!(als_text(b"abc").as_deref(), Some("abc"));
        assert!(matches!(als_text(b"abc"), Some(Cow::Borrowed(_))));
        assert_eq!(
            als_text(b"\xff\xfea\x00\xe4\x00").as_deref(),
            Some("a\u{e4}")
        );
        assert_eq!(
            als_text(b"\xfe\xff\x00a\x00\xe4").as_deref(),
            Some("a\u{e4}")
        );
        // A lone surrogate and an odd last byte become U+FFFD.
        assert_eq!(
            als_text(b"\xff\xfe\x00\xd8a\x00").as_deref(),
            Some("\u{fffd}a")
        );
        assert_eq!(als_text(b"\xff\xfea\x00b").as_deref(), Some("a\u{fffd}"));
        assert_eq!(als_text(b"\xff\xfe").as_deref(), Some(""));
        assert_eq!(als_text(b"\xff\x00a"), None);
        assert_eq!(als_text(b"a\xff"), None);
    }

    #[test]
    fn vergleichsform_nach_vertrag() {
        let f = |t: &str| vergleichsform(t).text;
        assert_eq!(f("Erika Beispiel"), "erika beispiel");
        assert_eq!(f("Erika\nBeispiel"), "erika beispiel");
        assert_eq!(f("Erika\r\nBeispiel"), "erika beispiel");
        assert_eq!(f("Erika  \t Beispiel"), "erika beispiel");
        assert_eq!(f("Erika\u{a0}Beispiel"), "erika beispiel");
        assert_eq!(f("Erika \n  Beispiel"), "erika beispiel");
        assert_eq!(f("Erika\n\nBeispiel"), "erika\nbeispiel");
        assert_eq!(f("Erika\r\n \r\nBeispiel"), "erika\nbeispiel");
        assert_eq!(
            f("E\u{200b}ri\u{200c}k\u{200d}a\u{2060} Bei\u{feff}spiel"),
            "erika beispiel"
        );
        assert_eq!(f("Ju\u{308}rgen"), f("J\u{fc}rgen"));
        assert_eq!(f("J\u{dc}RGEN"), "j\u{fc}rgen");
        assert_eq!(f("  a  \n"), "a");
        assert_eq!(f(""), "");
        assert_eq!(f("\u{200b}"), "");
        // Homoglyphs and escapes stay apart (contract 9.4, open).
        assert_ne!(f("\u{435}rika"), f("erika"));
        assert_ne!(f("Erika&nbsp;Beispiel"), f("Erika Beispiel"));
    }

    #[test]
    fn zeile_eines_treffers() {
        let v = vergleichsform("a\n\n  Erika\nBeispiel\r\nc");
        let pos = v.text.find("erika").expect("hit");
        assert_eq!(v.zeile(pos), 3);
        assert_eq!(v.zeile(v.text.find("beispiel").expect("hit")), 4);
        assert_eq!(v.zeile(v.text.find('c').expect("hit")), 5);
        assert_eq!(v.zeile(0), 1);
        assert_eq!(vergleichsform("").zeile(0), 1);
        assert_eq!(vergleichsform("\n\nx").zeile(0), 3);
    }

    #[test]
    fn anfangszeichen_nur_in_folgezeilen() {
        // The first line keeps its signs; a following line loses them (S3).
        assert_eq!(vergleichsform("# a\n# b").text, "# a b");
        assert_eq!(skelettform("> a\n> b").text, "> a b");
    }

    #[test]
    fn alle_treffer_als_wort() {
        assert_eq!(treffer_wort("abc abc xabc abc", "abc"), [0, 4, 13]);
        assert_eq!(treffer_wort("abc", ""), Vec::<usize>::new());
        assert_eq!(treffer_wort("äabc abc", "abc"), [6]);
    }
}
