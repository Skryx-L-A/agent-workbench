//! The form of the conversation of a session on every system (contract 1, "Ablage des Gesprächs"): the closed file
//! `gespraech.json`, the key of a harness session and the names inside the folder of a conversation. No call of the system;
//! the Unix steps in [`crate::gespraech`] and the Windows steps in [`crate::gespraech_win`] both read and write through it.

use einstellungen::json::{Wert, lesen, text_schreiben};

/// The file of the conversation inside its folder.
pub const DATEI: &str = "gespraech.json";

/// The state folder of the harness inside the folder of the conversation (bound at its place below the home).
pub const ZUSTAND: &str = "zustand";

/// The largest `gespraech.json` in bytes.
pub const DATEI_MAX: u64 = 4096;

/// The content of `gespraech.json`: harness, working folder, route and customer of the start file, the key of the harness
/// session (`None` for the conversation of a session of version 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gespraech {
    /// The harness of the start file.
    pub harness: String,
    /// The working folder of the start file, as written there.
    pub arbeitsordner: String,
    /// The route of the start file.
    pub route: String,
    /// The customer of the start file, `None` for `null`.
    pub kunde: Option<String>,
    /// The key of the harness session, a lower-case UUID v4, or `None` (version 1).
    pub kennung: Option<String>,
}

/// What step 5d found: the conversation of the predecessor that step 8 renames, and its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fortsetzung {
    /// The key of the predecessor session (`fortsetzung_von`).
    pub alt: String,
    /// The key of the harness session in its `gespraech.json`.
    pub kennung: String,
}

/// A lower-case UUID v4: `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`.
#[must_use]
pub fn ist_kennung(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            14 => *c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(c),
        })
}

/// The UUID v4 of 16 random bytes: the version and variant bits set, lower-case hex in the five groups.
#[must_use]
pub fn kennung_aus(mut b: [u8; 16]) -> String {
    // the cleared bits are added, not or-ed: both are the same here, and a sum has no equivalent mutant
    b[6] = 0x40 + (b[6] & 0x0f);
    b[8] = 0x80 + (b[8] & 0x3f);
    let h = crate::marke_regel::hex(&b);
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}

/// Reads `gespraech.json`: a closed object with exactly `fassung` (the integer 1), `harness`, `arbeitsordner` and
/// `route` (texts), `kunde` (a text or `null`) and `kennung` (a key of [`ist_kennung`] or `null`), after the JSON rules
/// of the contract. `None` for every other form.
#[must_use]
pub fn lesen_text(bytes: &[u8]) -> Option<Gespraech> {
    let Wert::Objekt(mut felder) = lesen(bytes).ok()? else {
        return None;
    };
    let mut nehmen = |name: &str| {
        let i = felder.iter().position(|(n, _)| n == name)?;
        Some(felder.remove(i).1)
    };
    if nehmen("fassung")? != Wert::Ganzzahl("1".to_owned()) {
        return None;
    }
    let (Wert::Text(harness), Wert::Text(arbeitsordner), Wert::Text(route)) = (
        nehmen("harness")?,
        nehmen("arbeitsordner")?,
        nehmen("route")?,
    ) else {
        return None;
    };
    let kunde = match nehmen("kunde")? {
        Wert::Null => None,
        Wert::Text(k) => Some(k),
        _ => return None,
    };
    let kennung = match nehmen("kennung")? {
        Wert::Null => None,
        Wert::Text(k) if ist_kennung(&k) => Some(k),
        _ => return None,
    };
    felder.is_empty().then_some(Gespraech {
        harness,
        arbeitsordner,
        route,
        kunde,
        kennung,
    })
}

/// The text of `gespraech.json`, in the order of the contract, with a line end.
#[must_use]
pub fn text(g: &Gespraech) -> String {
    format!(
        "{{\"fassung\":1,\"harness\":{},\"arbeitsordner\":{},\"route\":{},\"kunde\":{},\"kennung\":{}}}\n",
        text_schreiben(&g.harness),
        text_schreiben(&g.arbeitsordner),
        text_schreiben(&g.route),
        g.kunde
            .as_deref()
            .map_or_else(|| "null".to_owned(), text_schreiben),
        g.kennung
            .as_deref()
            .map_or_else(|| "null".to_owned(), text_schreiben)
    )
}
