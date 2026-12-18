//! The form of a request (rule S1) and of a target (rule S3), contract section 3.1.

use crate::typen::{Anfrage, Roh};

/// The most bytes of `inhalt` (UTF-8).
pub const INHALT_MAX: usize = 1_048_576;
/// The most bytes of `ziel` (UTF-8).
pub const ZIEL_MAX: usize = 512;
/// The fewest and the most characters of `grund`.
pub const GRUND_ZEICHEN: std::ops::RangeInclusive<usize> = 8..=500;

/// The kind of a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// `anlegen`.
    Anlegen,
    /// `aendern`.
    Aendern,
    /// `umklassieren`.
    Umklassieren,
}

/// A request that passed the form of section 3.1; the references point into the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form<'a> {
    /// The kind.
    pub art: Art,
    /// The target; `None` if the field is missing or `null`. It may still be empty.
    pub ziel: Option<&'a str>,
    /// The hash the writer saw; `None` for `anlegen`.
    pub vorher: Option<&'a str>,
    /// The class the writer named; `None` if the field is missing.
    pub klasse: Option<&'a str>,
    /// The customer the writer named; `None` if the field is missing or `null`.
    pub kunde: Option<&'a str>,
    /// True if the field `kunde` is there, also as `null`.
    pub kunde_da: bool,
    /// True if the field `grund` is there.
    pub grund: bool,
}

/// True if `s` is 64 lower-case hexadecimal digits.
#[must_use]
pub fn ist_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// True if `g` has the form of a reason: 8 to 500 characters, no control character, no space at the start or at the end.
#[must_use]
pub fn grund_form(g: &str) -> bool {
    GRUND_ZEICHEN.contains(&g.chars().count())
        && !g.chars().any(|c| c.is_ascii_control())
        && !g.starts_with(' ')
        && !g.ends_with(' ')
}

/// True if `z` has the form of a target (rule S3): at most 512 bytes, segments split by `/`, none empty, none `.` or `..`,
/// none starting with a dot, no control character, no backslash, ending with `.md`.
#[must_use]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "contract schreibtor 3.1 names the ending `.md` exactly; a target ending in `.MD` is refused"
)]
pub fn ziel_form(z: &str) -> bool {
    z.len() <= ZIEL_MAX
        && !z.chars().any(|c| c.is_ascii_control() || c == '\\')
        && z.ends_with(".md")
        && z.split('/').all(|t| !t.is_empty() && !t.starts_with('.'))
}

/// Checks the form of a request (rule S1); `None` means the request is invalid.
#[must_use]
pub fn pruefen(anfrage: &Anfrage) -> Option<Form<'_>> {
    let Anfrage::Felder(f) = anfrage else {
        return None;
    };
    let art = match &f.art {
        Some(Roh::Text(t)) => match t.as_str() {
            "anlegen" => Art::Anlegen,
            "aendern" => Art::Aendern,
            "umklassieren" => Art::Umklassieren,
            _ => return None,
        },
        _ => return None,
    };
    let ziel = match &f.ziel {
        None | Some(Roh::Null) => None,
        Some(Roh::Text(t)) => Some(t.as_str()),
        Some(Roh::Andere) => return None,
    };
    if art == Art::Umklassieren {
        if f.inhalt.is_some() {
            return None;
        }
    } else {
        match &f.inhalt {
            Some(Roh::Text(t)) if t.len() <= INHALT_MAX => {}
            _ => return None,
        }
    }
    let vorher = match (&f.vorher_sha256, art) {
        (None | Some(Roh::Null), Art::Anlegen) => None,
        (_, Art::Anlegen) => return None,
        (Some(Roh::Text(t)), _) if ist_hex64(t) => Some(t.as_str()),
        _ => return None,
    };
    let klasse = match &f.klasse {
        None => None,
        Some(Roh::Text(t)) => Some(t.as_str()),
        Some(_) => return None,
    };
    let kunde = match &f.kunde {
        None | Some(Roh::Null) => None,
        Some(Roh::Text(t)) => Some(t.as_str()),
        Some(Roh::Andere) => return None,
    };
    let kunde_da = f.kunde.is_some();
    let auto = klasse.is_none_or(|k| k == "auto");
    if art == Art::Umklassieren {
        if klasse.is_none() || !kunde_da || auto {
            return None;
        }
    } else if kunde_da && auto {
        return None;
    }
    let grund = match &f.grund {
        None => false,
        Some(Roh::Text(g)) => {
            if !grund_form(g) || (art != Art::Umklassieren && auto) {
                return None;
            }
            true
        }
        Some(_) => return None,
    };
    Some(Form {
        art,
        ziel,
        vorher,
        klasse,
        kunde,
        kunde_da,
        grund,
    })
}
