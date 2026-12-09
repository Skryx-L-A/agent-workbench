//! The call of the program (contract 8, section 4): the options for every mode, `--betriebsart`, and the order of the check.
//! The options of a mode are read by the mode itself (section 9 for `openai-lokal`).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::betriebsart::{self, ArtOptionen, Betriebsart};
use crate::kosten::{self, Kosten};

/// The options for every mode, except `--betriebsart`.
#[cfg(unix)]
pub const GEMEINSAM: [&str; 5] = [SOCKET, SOCKET_RECHTE, SITZUNG, ROUTE, PROTOKOLL];
/// The options for every mode, except `--betriebsart`. Under Windows there is no `--socket` and no `--socket-rechte`: the
/// process binds its own session port and names it in its ready line (section 17a.3, addendum E1), so either option is
/// unknown there (`mw.aufruf`).
#[cfg(windows)]
pub const GEMEINSAM: [&str; 3] = [SITZUNG, ROUTE, PROTOKOLL];

/// The socket of the entrance (Unix only).
pub const SOCKET: &str = "--socket";
/// The mode of that socket, exactly `0600` (Unix only).
pub const SOCKET_RECHTE: &str = "--socket-rechte";
/// The session from the checked start file.
pub const SITZUNG: &str = "--sitzung";
/// The route from the checked start file.
pub const ROUTE: &str = "--route";
/// The folder of the chain.
pub const PROTOKOLL: &str = "--protokoll";

/// The option that chooses the mode; without it the mode is `openai-lokal`.
pub const BETRIEBSART: &str = "--betriebsart";

/// The switch of a trial run (section 9).
pub const PROBELAUF: &str = "--probelauf";
/// The switch of the administration for the whole path in the field `pfad` of the line (section 8); off by default.
pub const PROTOKOLL_PFAD_VOLL: &str = "--protokoll-pfad-voll";
/// The switch of the administration for a target of mode 1 whose name resolves to a public address (decision E2 of
/// 03.12.2026; the field `ziel_oeffentlich` of the route in the settings); off by default. Refused with mode 2.
pub const ZIEL_OEFFENTLICH: &str = "--ziel-oeffentlich";
/// The switches without a value.
pub const SCHALTER: [&str; 3] = [PROBELAUF, PROTOKOLL_PFAD_VOLL, ZIEL_OEFFENTLICH];
/// The markers of a trial run.
pub const MARKER: &str = "--marker";
/// The count file of a trial run.
pub const MARKER_ZAEHLUNG: &str = "--marker-zaehlung";
/// At most this many markers.
pub const MARKER_MAX: usize = 16;

/// Longest socket path in bytes (`sun_path` without the closing zero).
pub const SOCKET_MAX: usize = 107;
/// Longest path of a key file and of the protocol folder in bytes.
pub const PFAD_MAX: usize = 1024;

/// Why a call is refused: `mw.aufruf` or `mw.betriebsart_unbekannt` (both exit 64).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufruffehler {
    /// Unknown or doubled option, missing value, missing option or a wrong form (`mw.aufruf`).
    Aufruf,
    /// The mode is unknown or not built (`mw.betriebsart_unbekannt`).
    BetriebsartUnbekannt,
    /// The trial options are not all three, or a marker or the count file has a wrong form (`mw.probelauf_aufruf`).
    ProbelaufAufruf,
}

/// The options of a trial run: the markers in the order of the call and the count file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probelauf {
    /// The markers (1 to 16, different).
    pub marker: Vec<String>,
    /// The count file.
    pub datei: PathBuf,
}

/// A checked call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aufruf {
    /// The mode of the process.
    pub betriebsart: Betriebsart,
    /// Path of the socket (Unix only; under Windows the process binds its own session port).
    #[cfg(unix)]
    pub socket: PathBuf,
    /// Session from the checked start file.
    pub sitzung: String,
    /// Route from the checked start file.
    pub route: String,
    /// Folder of the chain.
    pub protokoll: PathBuf,
    /// The options of the mode.
    pub art: ArtOptionen,
    /// Whether the whole path stands in the field `pfad` of the line (`--protokoll-pfad-voll`).
    pub pfad_voll: bool,
    /// Whether the target of mode 1 may resolve to a public address (`--ziel-oeffentlich`).
    pub ziel_oeffentlich: bool,
    /// The trial run, if all three options are given.
    pub probelauf: Option<Probelauf>,
    /// The cost options of mode 1 (section 8a); empty in mode 2, where they are a call error.
    pub kosten: Kosten,
}

/// Reads the arguments after the program name in the order of section 4: all options (unknown or doubled:
/// `mw.aufruf`), then `--betriebsart`, then the trial options (`mw.probelauf_aufruf`), then completeness and form for
/// the mode (`mw.aufruf`).
///
/// # Errors
/// [`Aufruffehler`] as above.
pub fn lies(args: &[OsString]) -> Result<Aufruf, Aufruffehler> {
    let (mut werte, gesetzt) = optionen_lesen(args).ok_or(Aufruffehler::Aufruf)?;
    let [schalter, pfad_voll, ziel_oeffentlich] = SCHALTER.map(|name| gesetzt.contains(&name));
    let art = match werte.remove(BETRIEBSART) {
        None => Betriebsart::OpenaiLokal,
        Some(name) => Betriebsart::aus_name(&name).ok_or(Aufruffehler::BetriebsartUnbekannt)?,
    };
    let probelauf = probelauf_lesen(
        schalter,
        werte.remove(MARKER),
        werte.remove(MARKER_ZAEHLUNG),
    )?;
    if ziel_oeffentlich && art != Betriebsart::OpenaiLokal {
        // a switch of the local route only, like an option of another mode: mode 2 resolves no target at the start
        return Err(Aufruffehler::Aufruf);
    }
    // The cost options belong to mode 1 only (section 8a); in mode 2 they stay in `werte` and are a call error below.
    let kosten = if art == Betriebsart::OpenaiLokal {
        kosten::lies(&mut werte).map_err(|()| Aufruffehler::Aufruf)?
    } else {
        Kosten::default()
    };
    let [sitzung, route, protokoll] = [SITZUNG, ROUTE, PROTOKOLL].map(|name| werte.remove(name));
    #[cfg(unix)]
    let eingang = [SOCKET, SOCKET_RECHTE].map(|name| werte.remove(name));
    let art_optionen = betriebsart::optionen_lesen(art, &mut werte);
    if !werte.is_empty() {
        // An option of another mode.
        return Err(Aufruffehler::Aufruf);
    }
    let (Some(sitzung), Some(route), Some(protokoll), Some(art_optionen)) =
        (sitzung, route, protokoll, art_optionen)
    else {
        return Err(Aufruffehler::Aufruf);
    };
    #[cfg(unix)]
    let socket = match eingang {
        [Some(socket), Some(rechte)] if pfad_ok(&socket, SOCKET_MAX) && rechte == "0600" => {
            PathBuf::from(socket)
        }
        _ => return Err(Aufruffehler::Aufruf),
    };
    let gut = kennung_ok(&sitzung) && kennung_ok(&route) && pfad_ok(&protokoll, PFAD_MAX);
    if !gut {
        return Err(Aufruffehler::Aufruf);
    }
    Ok(Aufruf {
        betriebsart: art,
        #[cfg(unix)]
        socket,
        sitzung,
        route,
        protokoll: PathBuf::from(protokoll),
        art: art_optionen,
        pfad_voll,
        ziel_oeffentlich,
        probelauf,
        kosten,
    })
}

/// The trial options (section 9): all three or none; 1 to 16 markers `^[A-Z0-9-]{1,32}$` without a double, an
/// absolute path for the count file.
fn probelauf_lesen(
    schalter: bool,
    marker: Option<String>,
    datei: Option<String>,
) -> Result<Option<Probelauf>, Aufruffehler> {
    let (marker, datei) = match (schalter, marker, datei) {
        (false, None, None) => return Ok(None),
        (true, Some(m), Some(d)) => (m, d),
        _ => return Err(Aufruffehler::ProbelaufAufruf),
    };
    let liste: Vec<String> = marker.split(',').map(str::to_owned).collect();
    let mut sortiert = liste.clone();
    sortiert.sort();
    sortiert.dedup();
    let gut = liste.len() <= MARKER_MAX
        && sortiert.len() == liste.len()
        && liste.iter().all(|m| marker_ok(m))
        && pfad_ok(&datei, PFAD_MAX);
    if !gut {
        return Err(Aufruffehler::ProbelaufAufruf);
    }
    Ok(Some(Probelauf {
        marker: liste,
        datei: PathBuf::from(datei),
    }))
}

/// A marker `^[A-Z0-9-]{1,32}$`.
#[must_use]
pub fn marker_ok(m: &str) -> bool {
    (1..=32).contains(&m.len())
        && m.bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'-')
}

/// Reads the options: every name in [`SCHALTER`] is a switch without a value, every other option has exactly one
/// value. Every name known (for every mode or for a mode), none twice, every part UTF-8. Returns the values and the
/// switches that are set.
fn optionen_lesen(args: &[OsString]) -> Option<(BTreeMap<String, String>, Vec<&'static str>)> {
    let mut werte = BTreeMap::new();
    let mut gesetzt: Vec<&'static str> = Vec::new();
    let mut rest = args;
    while let Some((name, danach)) = rest.split_first() {
        let name = name.to_str()?;
        if let Some(schalter) = SCHALTER.into_iter().find(|s| *s == name) {
            if gesetzt.contains(&schalter) {
                return None;
            }
            gesetzt.push(schalter);
            rest = danach;
            continue;
        }
        let bekannt = [BETRIEBSART, MARKER, MARKER_ZAEHLUNG].contains(&name)
            || GEMEINSAM.contains(&name)
            || betriebsart::alle_optionen().contains(&name)
            || kosten::OPTIONEN.contains(&name)
            || name == kosten::PROJEKT;
        let (wert, danach) = danach.split_first()?;
        if !bekannt {
            return None;
        }
        if werte
            .insert(name.to_owned(), wert.to_str()?.to_owned())
            .is_some()
        {
            return None;
        }
        rest = danach;
    }
    Some((werte, gesetzt))
}

/// A path of the call in the form of this system: [`pfad_ok_unix`] under Unix.
#[cfg(unix)]
#[must_use]
pub fn pfad_ok(pfad: &str, max: usize) -> bool {
    pfad_ok_unix(pfad, max)
}

/// A path of the call in the form of this system: [`pfad_ok_windows`] under Windows.
#[cfg(windows)]
#[must_use]
pub fn pfad_ok(pfad: &str, max: usize) -> bool {
    pfad_ok_windows(pfad, max)
}

/// A Windows path of the call (section 17a.3, addendum E1): the form of `winsys::windows_pfad` (drive letter, colon,
/// backslash, segments without `< > : " / \ | ? *`, control characters, a dot or space at the end and device names; no UNC
/// and no device path), not the drive root alone, at most `max` bytes. It stands on every system, so the Mac tests it.
#[must_use]
pub fn pfad_ok_windows(pfad: &str, max: usize) -> bool {
    pfad.len() <= max && pfad.len() > 3 && winsys::windows_pfad(pfad)
}

/// An absolute path without a segment `.` or `..`, without an empty segment and without a control character
/// (U+0000 to U+001F, U+007F to U+009F), at most `max` bytes.
#[must_use]
pub fn pfad_ok_unix(pfad: &str, max: usize) -> bool {
    pfad.len() <= max
        && pfad.strip_prefix('/').is_some_and(|rest| {
            rest.split('/').all(|teil| {
                !teil.is_empty() && teil != "." && teil != ".." && !teil.chars().any(steuerzeichen)
            })
        })
}

fn steuerzeichen(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// A name `^[a-z0-9][a-z0-9._-]{0,63}$` (session and route).
#[must_use]
pub fn kennung_ok(s: &str) -> bool {
    let klein = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    s.len() <= 64
        && s.as_bytes().first().is_some_and(klein)
        && s.bytes()
            .all(|c| klein(&c) || matches!(c, b'.' | b'_' | b'-'))
}

/// A model `^[A-Za-z0-9._:/@+-]{1,128}$` (as `modell` in contract 1).
#[must_use]
pub fn modell_ok(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._:/@+-".contains(&c))
}

#[cfg(test)]
mod tests {
    use super::{kennung_ok, marker_ok, modell_ok, pfad_ok_unix, pfad_ok_windows};

    /// The Windows form of a path (section 17a.3, addendum E1), checked on every system.
    #[test]
    fn a_windows_path_has_limits() {
        assert!(pfad_ok_windows(r"C:\heim\protokoll", 1024));
        assert!(pfad_ok_windows(r"d:\a", 4));
        assert!(!pfad_ok_windows(r"d:\ab", 4));
        assert!(!pfad_ok_windows(r"C:\", 1024));
        assert!(!pfad_ok_windows("/heim/beispiel/protokoll", 1024));
        assert!(!pfad_ok_windows(r"\\server\freigabe\a", 1024));
        assert!(!pfad_ok_windows(r"\\?\C:\a", 1024));
        assert!(!pfad_ok_windows(r"C:\a\..\b", 1024));
        assert!(!pfad_ok_windows(r"C:\a\b:strom", 1024));
        assert!(!pfad_ok_windows(r"C:\a\NUL", 1024));
        assert!(!pfad_ok_windows("C:\\a\u{1f}", 1024));
        assert!(!pfad_ok_windows(r"C:\a\", 1024));
    }

    #[test]
    fn a_marker_has_limits() {
        assert!(marker_ok("MK-0"));
        assert!(marker_ok(&"A".repeat(32)));
        assert!(!marker_ok(&"A".repeat(33)));
        assert!(!marker_ok(""));
        assert!(!marker_ok("mk"));
        assert!(!marker_ok("A_B"));
        assert!(!marker_ok("A B"));
    }

    #[test]
    fn a_path_has_limits() {
        assert!(pfad_ok_unix("/a", 2));
        assert!(!pfad_ok_unix("/ab", 2));
        assert!(pfad_ok_unix(&format!("/{}", "a".repeat(106)), 107));
        assert!(!pfad_ok_unix(&format!("/{}", "a".repeat(107)), 107));
        assert!(!pfad_ok_unix("/", 9));
        assert!(!pfad_ok_unix("a/b", 9));
        assert!(!pfad_ok_unix("/a//b", 9));
        assert!(!pfad_ok_unix("/a/", 9));
        assert!(!pfad_ok_unix("/a/./b", 9));
        assert!(!pfad_ok_unix("/a/../b", 9));
        assert!(pfad_ok_unix("/a/.b/..c", 9));
        assert!(!pfad_ok_unix("/a\u{1f}", 9));
        assert!(!pfad_ok_unix("/a\u{0}", 9));
        assert!(!pfad_ok_unix("/a\u{7f}", 9));
        assert!(!pfad_ok_unix("/a\u{9f}", 9));
        assert!(pfad_ok_unix("/a\u{a0} b", 9));
    }

    #[test]
    fn a_name_has_limits() {
        assert!(kennung_ok("s-2"));
        assert!(kennung_ok("0"));
        assert!(kennung_ok(&"a".repeat(64)));
        assert!(!kennung_ok(&"a".repeat(65)));
        assert!(!kennung_ok(""));
        assert!(!kennung_ok("-a"));
        assert!(!kennung_ok(".a"));
        assert!(!kennung_ok("S-2"));
        assert!(!kennung_ok("a/b"));
        assert!(kennung_ok("a._-9"));
    }

    #[test]
    fn a_model_has_limits() {
        assert!(modell_ok("beispiel/modell:1b"));
        assert!(modell_ok("A@b+c_d"));
        assert!(modell_ok(&"a".repeat(128)));
        assert!(!modell_ok(&"a".repeat(129)));
        assert!(!modell_ok(""));
        assert!(!modell_ok("a b"));
        assert!(!modell_ok("a\"b"));
    }
}
