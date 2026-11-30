//! The rule for a Windows path, in one place (contract `rust/spec/windows-einschluss`, "Einschlussdatei (`konfig`)").
//!
//! The enclosure file (stage 8) and the start file of contract 1 under Windows (`arbeitsordner`) use this one function.
//! It is pure: text in, answer out. It does not touch the file system and runs on every host, so both sides of the
//! rule are tested on every system. What needs the file system (a folder that exists, a link or a short name, stages 10
//! to 13) is not part of it.

/// The longest path in bytes of UTF-8.
pub const PFAD_MAX: usize = 1024;

/// `true` when `text` is a Windows path of the contract: a drive letter, a colon, a backslash and at least one segment,
/// separated by `\`, at most [`PFAD_MAX`] bytes of UTF-8.
///
/// A segment is not empty (so no `\\` and no `\` at the end), holds none of `< > : " / | ?` and `*`, holds no control
/// character (U+0000 to U+001F, U+007F to U+009F, as in contract 1: the C1 controls too), does not end on a dot or a space (so `.` and `..` are out) and is no device
/// name. A device name is `CON`, `PRN`, `AUX` or `NUL`, or `COM0` to `COM9`, or `LPT0` to `LPT9`, in any case, alone or
/// followed by a dot and an extension (`com1.txt`); spaces before that dot belong to the name (`con .txt`). Refused are
/// the drive root alone (`C:\`), a drive without backslash (`C:x`), a relative path, a UNC path (`\\server\share`) and a
/// device path (`\\?\`, `\\.\`), as none of them starts with a drive letter, a colon and a backslash.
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

/// `true` when two Windows paths name the same place by their text: equal without regard to case. The comparison maps
/// each character to its upper case when that is one character (the simple mapping); the file system has its own table,
/// so a final answer for two real folders stays with the stages that look at the file system.
#[must_use]
pub fn pfad_gleich(a: &str, b: &str) -> bool {
    a.chars().map(gross).eq(b.chars().map(gross))
}

fn gross(zeichen: char) -> char {
    let mut gross = zeichen.to_uppercase();
    match (gross.next(), gross.next()) {
        (Some(eins), None) => eins,
        _ => zeichen,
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

/// The part of the segment before the first dot, without the spaces at its end, is a device name in any case.
fn ist_geraet(segment: &str) -> bool {
    let name = segment.split('.').next().unwrap_or_default();
    let name = name.trim_end_matches(' ').as_bytes();
    let mit_ziffer = |vorsatz: &[u8; 3]| {
        name.len() == 4 && name[..3].eq_ignore_ascii_case(vorsatz) && name[3].is_ascii_digit()
    };
    ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|g| name.eq_ignore_ascii_case(g.as_bytes()))
        || mit_ziffer(b"COM")
        || mit_ziffer(b"LPT")
}
