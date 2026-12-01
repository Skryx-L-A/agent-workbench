//! The rule for a Windows path, in one place (contract `rust/spec/windows-einschluss`, rule "Windows-Pfad", and its
//! addendum "eine Stelle der Pfadregel").
//!
//! The enclosure file (`einschluss::konfig_windows`), the start file under Windows (`start::Pfadform`) and the Windows
//! calls of the starter (`winsys`) all take the rule from here. The crate is pure: text in, answer out. It touches no
//! file system and runs on every host, so both sides of the rule are tested on every system. What needs the file system
//! (a folder that exists, a link, a short name, the case table of the volume) is not part of it.

/// The longest path in bytes of UTF-8.
pub const PFAD_MAX: usize = 1024;

/// `true` when `text` is a Windows path of the contract: a drive letter, a colon, a backslash and at least one segment,
/// separated by `\`, at most [`PFAD_MAX`] bytes of UTF-8.
///
/// A segment is not empty (so no `\\` and no `\` at the end), holds none of `< > : " / | ?` and `*`, holds no control
/// character (U+0000 to U+001F, U+007F to U+009F, as in contract 1: the C1 controls too), does not end on a dot or a
/// space (so `.` and `..` are out) and is no device name ([`ist_geraet`]). Refused are the drive root alone (`C:\`, see
/// [`ist_laufwerkswurzel`]), a drive without backslash (`C:x`), a relative path, a UNC path (`\\server\share`) and a
/// device path (`\\?\`, `\\.\`), as none of them is a drive letter, a colon, a backslash and a segment.
#[must_use]
pub fn ist_windows_pfad(text: &str) -> bool {
    if text.len() > PFAD_MAX {
        return false;
    }
    let mut zeichen = text.chars();
    let (Some(laufwerk), Some(':'), Some('\\')) = (zeichen.next(), zeichen.next(), zeichen.next())
    else {
        return false;
    };
    // `split` gives one empty segment for an empty rest, and an empty segment is refused: the drive root alone fails here
    laufwerk.is_ascii_alphabetic() && zeichen.as_str().split('\\').all(ist_segment)
}

/// `true` when `text` is a drive root alone: a drive letter, a colon and a backslash (`C:\`, `d:\`), nothing else.
///
/// The root is no Windows path of the contract ([`ist_windows_pfad`] refuses it: no work folder, project root or program
/// folder is a whole drive). The starter still opens it by its path, because the grants go to every parent of a work
/// folder down to the root (contract windows-einschluss, addendum "Vorprobe V1", point 2). A caller that needs the root
/// asks for it with this function, by name; the rule itself never lets it through.
#[must_use]
pub fn ist_laufwerkswurzel(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// `true` when two Windows paths may name the same place by their text, without regard to case.
///
/// The answer leans to "equal" (fail closed): two paths count as equal when their characters agree after the simple
/// upper-case mapping, or after the simple lower-case mapping (each character to one character; a character whose mapping
/// gives more than one stays as it is, so `ß` is not `SS`). The system compares with its own case table
/// (`CompareStringOrdinal` with `bIgnoreCase`, contract windows-einschluss, addendum "Ordner-Schlüssel", point 2); that
/// table is not known here. Taking both mappings counts more pairs as equal than either one alone: `K` and KELVIN SIGN
/// (U+212A) are equal by the lower case, `ς` and `σ` by the upper case. A caller uses the answer only to refuse (a
/// duplicate in a list, a program folder equal to the work folder); the folder key never uses it (it takes the bytes of the
/// final path, without any mapping).
#[must_use]
pub fn pfad_gleich(a: &str, b: &str) -> bool {
    a.chars().map(gross).eq(b.chars().map(gross)) || a.chars().map(klein).eq(b.chars().map(klein))
}

fn gross(zeichen: char) -> char {
    eins(zeichen.to_uppercase()).unwrap_or(zeichen)
}

fn klein(zeichen: char) -> char {
    eins(zeichen.to_lowercase()).unwrap_or(zeichen)
}

/// The one character of a mapping, `None` when it gives more than one.
fn eins(mut abbild: impl Iterator<Item = char>) -> Option<char> {
    match (abbild.next(), abbild.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

fn ist_segment(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.ends_with(['.', ' '])
        && !segment.chars().any(ist_verboten)
        && !ist_geraet(segment)
}

/// A character that no segment holds: `< > : " / | ? *` and the control characters. The backslash is no part of it, as
/// the split at the backslash has taken it out of every segment already.
fn ist_verboten(zeichen: char) -> bool {
    matches!(
        zeichen,
        '<' | '>' | ':' | '"' | '/' | '|' | '?' | '*' | '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}'
    )
}

/// `true` when the segment `segment` names a device of Windows.
///
/// The name is the part of the segment before the first dot, without the spaces at its end (`con .txt` is `CON`). It is a
/// device name in any case of the ASCII letters: `CON`, `PRN`, `AUX`, `NUL`, or `COM` and `LPT` followed by one digit `0`
/// to `9` or one of the superscript digits `¹`, `²`, `³` (U+00B9, U+00B2, U+00B3). Source for the superscript digits:
/// Microsoft, "Naming Files, Paths, and Namespaces": "Windows recognizes the 8-bit ISO/IEC 8859-1 superscript digits ¹,
/// ², and ³ as digits and treats them as valid parts of COM# and LPT# device names, making them reserved in every
/// directory." The console devices `CONIN$` and `CONOUT$` are device names too, in any case of the letters: Win32 opens
/// them as the console, and the rule is stricter that way (decision of the orchestrator, 01.12.2026).
#[must_use]
pub fn ist_geraet(segment: &str) -> bool {
    let name = segment.split('.').next().unwrap_or_default();
    let name = name.trim_end_matches(' ');
    if name.eq_ignore_ascii_case("CONIN$") || name.eq_ignore_ascii_case("CONOUT$") {
        return true;
    }
    let mut zeichen = name.chars();
    let vorsatz: String = zeichen
        .by_ref()
        .take(3)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    match (vorsatz.as_str(), zeichen.next(), zeichen.next()) {
        ("CON" | "PRN" | "AUX" | "NUL", None, _) => true,
        ("COM" | "LPT", Some(ziffer), None) => {
            ziffer.is_ascii_digit() || matches!(ziffer, '\u{b9}' | '\u{b2}' | '\u{b3}')
        }
        _ => false,
    }
}
