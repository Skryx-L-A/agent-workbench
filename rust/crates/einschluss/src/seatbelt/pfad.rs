//! Paths of the macOS profile: the POSIX path of the contract, resolved paths (version 2, section 3.3) and the path
//! barrier with a direction (version 2, section 3.4).

use unicode_normalization::UnicodeNormalization;

/// The links of the system to `/private/…`. A path that is one of them or lies below one is not resolved.
const VERWEISE: [&str; 3] = ["/tmp", "/var", "/etc"];

/// The longest POSIX path in bytes.
const PFAD_MAX: usize = 1024;

/// A POSIX path of the contract (version 1, "POSIX-Pfad"): absolute, normalized (no `//`, no `/` at the end, no `.` or
/// `..` part, not `/` alone), without control characters, `"` and `\`, at most 1024 bytes.
#[must_use]
pub fn posixpfad(p: &str) -> bool {
    if !p.starts_with('/') || p == "/" || p.ends_with('/') || p.contains("//") {
        return false;
    }
    if p.len() > PFAD_MAX
        || p.chars()
            .any(|c| matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '"' | '\\'))
    {
        return false;
    }
    p.split('/').skip(1).all(|t| t != "." && t != "..")
}

/// The path is not resolved (version 2, sections 1 and 3.3): not absolute, or `/tmp`, `/var`, `/etc` or below one of
/// them. The starter resolves with `F_GETPATH`; Seatbelt does not apply a rule on the link form to the real path
/// (measured S2).
#[must_use]
pub fn unaufgeloest(p: &str) -> bool {
    !p.starts_with('/')
        || VERWEISE
            .iter()
            .any(|v| p == *v || p.strip_prefix(*v).is_some_and(|r| r.starts_with('/')))
}

/// The form for a barrier comparison without regard to spelling: NFD, Unicode full case folding, NFD again (version 2,
/// section 3.4; as the reference `sperrform`, which folds each part; `/` is untouched by both steps, so the whole path
/// folds the same).
#[must_use]
pub fn falten(p: &str) -> String {
    let nfd: String = p.nfd().collect();
    caseless::default_case_fold_str(&nfd).nfd().collect()
}

/// `kind` is `eltern` or lies below it, without regard to spelling (a barrier).
#[must_use]
pub fn innerhalb(kind: &str, eltern: &str) -> bool {
    let (k, e) = (falten(kind), falten(eltern));
    let e = e.trim_end_matches('/');
    k == e || k.strip_prefix(e).is_some_and(|r| r.starts_with('/'))
}

/// One path is the other or lies below it, without regard to spelling.
#[must_use]
pub fn ueberlappt(a: &str, b: &str) -> bool {
    innerhalb(a, b) || innerhalb(b, a)
}

/// The direction of a path barrier (version 2, section 3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Richtung {
    /// Does the path lie really below the upper one? Byte for byte on resolved paths.
    Freigabe,
    /// Does the path overlap the upper one? Without regard to spelling.
    Sperre,
}

/// A path of a barrier is not resolved or not a POSIX path; the barrier gives no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unaufgeloest;

/// The path barrier with a direction (version 2, section 3.4). `Freigabe`: `pfad` lies really below `oben`, byte for
/// byte. `Sperre`: the two are equal or one lies below the other, after [`falten`].
///
/// # Errors
/// [`Unaufgeloest`] when one of the two is no POSIX path or not resolved (section 3.3).
pub fn grenze(richtung: Richtung, oben: &str, pfad: &str) -> Result<bool, Unaufgeloest> {
    if !posixpfad(oben) || !posixpfad(pfad) || unaufgeloest(oben) || unaufgeloest(pfad) {
        return Err(Unaufgeloest);
    }
    Ok(match richtung {
        Richtung::Freigabe => pfad.strip_prefix(oben).is_some_and(|r| r.starts_with('/')),
        Richtung::Sperre => ueberlappt(oben, pfad),
    })
}
