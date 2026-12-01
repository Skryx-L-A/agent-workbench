//! The line of the report to the core service (contract 1, "Meldung an den Dienst", "Zeile bei einem Scheitern"): its form
//! and its check. On every system, as it opens nothing: the report under Unix ([`crate::meldung`]) and under Windows
//! ([`crate::ablauf_win`]) write the same line.

use crate::fehler::Fehler;

/// The longest line of the report in bytes, with its line end (form agreed with the service).
pub const ZEILE_MAX: usize = 128;

/// The longest key of a line.
pub const GRUND_MAX: usize = 64;

/// The line of the report: `<code> <grund>\n`, the exit code and the key of the fault (never the reason in words).
#[must_use]
pub fn zeile(f: &Fehler) -> String {
    format!("{} {}\n", f.exitcode(), f.code())
}

/// Whether a key has the form of the report: 1 to [`GRUND_MAX`] characters of `[a-z0-9_.]`.
#[must_use]
pub fn grund_gut(grund: &str) -> bool {
    (1..=GRUND_MAX).contains(&grund.len())
        && grund
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
}

/// Whether `daten` (everything the service read) is exactly one line of the agreed form: at most [`ZEILE_MAX`] bytes,
/// `<code> <grund>\n` with a code from 1 to 255 (decimal, no leading zero) and a key of [`grund_gut`], nothing after it.
/// The service checks the same; everything else is `lauf.meldung_ungueltig` there.
#[must_use]
pub fn zeile_gut(daten: &[u8]) -> bool {
    // No check of the length of its own: the form below bounds a line at 3 + 1 + GRUND_MAX + 1 = 69 bytes, below
    // ZEILE_MAX, so a longer `daten` always fails the form (a check `> ZEILE_MAX` could never refuse on its own).
    let Some(text) = daten.strip_suffix(b"\n") else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return false;
    };
    let Some((code, grund)) = text.split_once(' ') else {
        return false;
    };
    let code_gut = !code.is_empty()
        && code.bytes().all(|b| b.is_ascii_digit())
        && !code.starts_with('0')
        && code.parse::<u16>().is_ok_and(|n| (1..=255).contains(&n));
    code_gut && grund_gut(grund)
}
