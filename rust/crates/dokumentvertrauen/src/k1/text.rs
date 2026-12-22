//! Zeichenklassen und Textscanner für die K1-Merkmale.

use super::unicode_tabellen::{GROSS, KLEIN, TITEL, UNGUELTIG, WORT};

fn enthaelt(grenzen: &[u32], z: char) -> bool {
    grenzen.partition_point(|&g| g <= z as u32) % 2 != 0
}

/// Python `[^\W\d_]`: auch nichtdezimale Zahlzeichen gehören zum Wort.
pub(super) fn ist_wort(z: char) -> bool {
    if z.is_ascii() {
        z.is_ascii_alphabetic()
    } else {
        enthaelt(WORT, z)
    }
}

pub(super) fn ist_gross(z: char) -> bool {
    if z.is_ascii() {
        z.is_ascii_uppercase()
    } else {
        enthaelt(GROSS, z)
    }
}

pub(super) fn ist_klein(z: char) -> bool {
    if z.is_ascii() {
        z.is_ascii_lowercase()
    } else {
        enthaelt(KLEIN, z)
    }
}

pub(super) fn ist_titel(z: char) -> bool {
    !z.is_ascii() && enthaelt(TITEL, z)
}

pub(super) fn ist_schlecht(z: char) -> bool {
    match z {
        '\n' | '\r' | '\t' => false,
        '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{fffd}' => true,
        '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}' => true,
        z if z.is_ascii() => false,
        z => enthaelt(UNGUELTIG, z),
    }
}

pub(super) fn woerter(text: &str, minimum: usize) -> impl Iterator<Item = &str> {
    text.split(|z| !ist_wort(z))
        .filter(move |w| w.chars().take(minimum).count() == minimum)
}

pub(super) fn ohne_code(text: &str) -> std::borrow::Cow<'_, str> {
    let Some((anfang, innen)) = text.split_once("```") else {
        return std::borrow::Cow::Borrowed(text);
    };
    let mut aus = String::with_capacity(text.len());
    aus.push_str(anfang);
    let mut teile = innen.split("```");
    while teile.next().is_some() {
        aus.push(' ');
        aus.push_str(teile.next().unwrap_or_default());
    }
    std::borrow::Cow::Owned(aus)
}

pub(super) fn zeilen(mut rest: &str) -> impl Iterator<Item = &str> {
    const TRENNER: [char; 10] = [
        '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        if let Some(i) = rest.find(TRENNER) {
            let (zeile, ende) = rest.split_at(i);
            let trenner = ende.chars().next()?;
            rest = &ende[trenner.len_utf8()..];
            if trenner == '\r' {
                rest = rest.strip_prefix('\n').unwrap_or(rest);
            }
            Some(zeile)
        } else {
            Some(std::mem::take(&mut rest))
        }
    })
}
