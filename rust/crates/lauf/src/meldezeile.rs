//! The line of the report to the core service (contract 1, "Meldung an den Dienst", "Zeile bei einem Scheitern"): its form
//! and its check. On every system, as it opens nothing: the report under Unix ([`crate::meldung`]) and under Windows
//! ([`crate::ablauf_win`]) write the same line.
//!
//! After a line of a fault the program waits for the receipt of the service (contract `dienst`, section 18, addendum of
//! 11.12.2026): [`quittung_abwarten`], at most [`QUITTUNG_FRIST`]. The receipt only lets the program end at once; with it,
//! without it, at the end of the connection or after the time limit the program ends with the same code. Under Windows the
//! service then finds the program still running when it takes the connection.

use std::time::{Duration, Instant};

use crate::fehler::Fehler;

/// The receipt of the service for a valid line of a fault: exactly these 9 bytes.
pub const QUITTUNG: &[u8] = b"quittung\n";

/// The longest wait for [`QUITTUNG`] after a line of a fault. Only the way of a fault waits; after `laeuft` the program never
/// waits for a receipt.
pub const QUITTUNG_FRIST: Duration = Duration::from_secs(5);

/// What one read of the connection gave, for [`quittung_abwarten`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gelesen {
    /// This many bytes came (more than 0).
    Daten(usize),
    /// The time limit of the read passed without a byte.
    Frist,
    /// The connection ended, or the read failed.
    Ende,
}

/// How the wait for the receipt ended. Only [`Quittung::Da`] is a receipt; the program ends the same way in every case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quittung {
    /// Exactly [`QUITTUNG`] came.
    Da,
    /// Other bytes came, or more than [`QUITTUNG`].
    Falsch,
    /// The connection ended before a whole receipt.
    Ende,
    /// The time limit passed before a whole receipt.
    Frist,
}

/// Waits at most `frist` for [`QUITTUNG`]. `lesen(puffer, bleibt)` reads at most `puffer.len()` bytes and waits at most
/// `bleibt`. The buffer holds one byte more than the receipt, so that more bytes in the same read are seen; a read never asks
/// for more than that, so no line of any length is read. The wait ends at once when the bytes so far are no beginning of the
/// receipt.
#[must_use]
pub fn quittung_abwarten(
    mut lesen: impl FnMut(&mut [u8], Duration) -> Gelesen,
    frist: Duration,
) -> Quittung {
    let ende = Instant::now() + frist;
    let mut puffer = [0_u8; QUITTUNG.len() + 1];
    let mut n = 0;
    loop {
        if !QUITTUNG.starts_with(&puffer[..n.min(QUITTUNG.len())]) || n > QUITTUNG.len() {
            return Quittung::Falsch;
        }
        if n == QUITTUNG.len() {
            return Quittung::Da;
        }
        let bleibt = ende.saturating_duration_since(Instant::now());
        if bleibt.is_zero() {
            return Quittung::Frist;
        }
        match lesen(&mut puffer[n..], bleibt) {
            Gelesen::Daten(k) if k > 0 && k <= puffer.len() - n => n += k,
            Gelesen::Daten(_) | Gelesen::Ende => return Quittung::Ende,
            Gelesen::Frist => return Quittung::Frist,
        }
    }
}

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

#[cfg(test)]
mod tests;
