//! Reads a start: stages 1 to 13 of contract 1 with the stages 4a, 9a, 11a, 11b, 12a, 13a, 13b and 13c of version 2, for the
//! request and for the start file.
//!
//! As in the settings reader, every check records its violation and the lowest stage wins.

use einstellungen::json::{self, Wert, feld};
use winpfad::ist_windows_pfad;

use crate::form::{Felder, harness_art, ist_marker_liste};
use crate::{EFFORT_WEGLASSEN, Fehler, GitAngaben, Marker, Startanfrage, Startdatei};

const GROESSE_MAX: usize = 4096;
const ORDNER_MAX: usize = 1024;
const MODELL_MAX: usize = 128;
const ANFRAGE: [&str; 7] = [
    "fassung",
    "harness",
    "modell",
    "route",
    "kunde",
    "projekt",
    "arbeitsordner",
];
const DATEI: [&str; 9] = [
    "fassung",
    "sitzung",
    "harness",
    "modell",
    "route",
    "kunde",
    "projekt",
    "arbeitsordner",
    "marker",
];
const ANFRAGE_2: [&str; 10] = [
    "fassung",
    "harness",
    "modell",
    "route",
    "kunde",
    "projekt",
    "arbeitsordner",
    "effort",
    "name",
    "berater",
];
const DATEI_2: [&str; 14] = [
    "fassung",
    "sitzung",
    "harness",
    "modell",
    "route",
    "kunde",
    "projekt",
    "arbeitsordner",
    "marker",
    "effort",
    "name",
    "fortsetzung_von",
    "berater",
    "git",
];
const MARKER: [&str; 2] = ["liste", "ordner"];
const GIT: [&str; 3] = ["repo", "name", "grundzweig"];
const AGENTENNAME_MAX: usize = 64;
const NAME_MAX: usize = 64;
/// The one harness whose start may leave out the model (contract 1, "copilot ohne Modell") or the effort ("Effort weglassen").
const COPILOT_OHNE_MODELL: &str = "copilot";
const EFFORT_MAX: usize = 16;

/// The rule for the path of `arbeitsordner`: the rule of the system that reads the start. Contract 1 knows POSIX paths;
/// under Windows the rule of the contract `windows-einschluss` for Windows paths holds instead, and a POSIX path under
/// Windows and a Windows path under Linux or macOS break stage 11 (`start.ordner_ungueltig`). The rule is a value, so
/// that both sides are tested on every system; only [`Pfadform::dieses_system`] depends on the build target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pfadform {
    /// An absolute, normalized POSIX path (Linux and macOS).
    Posix,
    /// A Windows path as `winpfad::ist_windows_pfad` defines it.
    Windows,
}

impl Pfadform {
    /// The rule of the system this program is built for.
    #[must_use]
    pub const fn dieses_system() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }

    fn ist_ordner(self, text: &str) -> bool {
        match self {
            Self::Posix => ist_ordner(text),
            Self::Windows => ist_windows_pfad(text),
        }
    }
}

/// Reads a request of the view. The bytes must not carry `sitzung`. `arbeitsordner` follows the path rule of this system
/// ([`Pfadform::dieses_system`]).
///
/// # Errors
/// Returns the [`Fehler`] of the lowest stage of contract 1 that the request violates.
pub fn lesen_anfrage(bytes: &[u8]) -> Result<Startanfrage, Fehler> {
    lesen_anfrage_nach(bytes, Pfadform::dieses_system())
}

/// Like [`lesen_anfrage`], with the path rule as an argument.
///
/// # Errors
/// Returns the [`Fehler`] of the lowest stage of contract 1 that the request violates.
pub fn lesen_anfrage_nach(bytes: &[u8], pfadform: Pfadform) -> Result<Startanfrage, Fehler> {
    let roh = lesen(bytes, false, pfadform)?;
    Ok(Startanfrage { felder: roh.felder })
}

/// Reads a start file of the service. The bytes must carry `sitzung`. `arbeitsordner` follows the path rule of this
/// system ([`Pfadform::dieses_system`]).
///
/// # Errors
/// Returns the [`Fehler`] of the lowest stage of contract 1 that the file violates.
pub fn lesen_datei(bytes: &[u8]) -> Result<Startdatei, Fehler> {
    lesen_datei_nach(bytes, Pfadform::dieses_system())
}

/// Like [`lesen_datei`], with the path rule as an argument.
///
/// # Errors
/// Returns the [`Fehler`] of the lowest stage of contract 1 that the file violates.
pub fn lesen_datei_nach(bytes: &[u8], pfadform: Pfadform) -> Result<Startdatei, Fehler> {
    let roh = lesen(bytes, true, pfadform)?;
    Ok(Startdatei {
        sitzung: roh.sitzung,
        felder: roh.felder,
        marker: roh.marker,
        fortsetzung_von: roh.fortsetzung_von,
        git: roh.git,
    })
}

/// The parts of a start that the reader has checked. Only returned when no violation was recorded.
struct Roh {
    sitzung: String,
    felder: Felder,
    marker: Option<Marker>,
    fortsetzung_von: Option<String>,
    git: Option<GitAngaben>,
}

fn lesen(bytes: &[u8], datei: bool, pfadform: Pfadform) -> Result<Roh, Fehler> {
    if bytes.len() > GROESSE_MAX {
        return Err(Fehler::ZuGross);
    }
    let wert = json::lesen(bytes).map_err(|_| Fehler::JsonUngueltig)?;
    let Wert::Objekt(felder) = wert else {
        return Err(Fehler::JsonUngueltig);
    };
    let mut befund = Befund::default();
    let roh = formlesen(&felder, datei, pfadform, &mut befund);
    befund.ergebnis()?;
    Ok(roh)
}

#[derive(Default)]
struct Befund {
    fehler: Vec<Fehler>,
}

impl Befund {
    fn melde(&mut self, fehler: Fehler) {
        self.fehler.push(fehler);
    }

    fn ergebnis(self) -> Result<(), Fehler> {
        match self.fehler.into_iter().min_by_key(Fehler::stufe) {
            Some(fehler) => Err(fehler),
            None => Ok(()),
        }
    }
}

fn formlesen(
    felder: &[(String, Wert)],
    datei: bool,
    pfadform: Pfadform,
    befund: &mut Befund,
) -> Roh {
    if !datei && feld(felder, "sitzung").is_some() {
        befund.melde(Fehler::SitzungNichtErlaubt);
    }
    if !datei && feld(felder, "marker").is_some() {
        befund.melde(Fehler::MarkerNichtErlaubt);
    }
    if !datei && feld(felder, "fortsetzung_von").is_some() {
        befund.melde(Fehler::FortsetzungNichtErlaubt);
    }
    let zwei = matches!(feld(felder, "fassung"), Some(Wert::Ganzzahl(zahl)) if zahl == "2");
    let erlaubt: &[&str] = match (datei, zwei) {
        (true, true) => &DATEI_2,
        (true, false) => &DATEI,
        (false, true) => &ANFRAGE_2,
        (false, false) => &ANFRAGE,
    };
    if felder
        .iter()
        .any(|(name, _)| !erlaubt.contains(&name.as_str()))
    {
        befund.melde(Fehler::SchluesselUnbekannt);
    }
    fassung(felder, befund);
    let sitzung = if datei {
        kennung(felder, "sitzung", befund)
            .unwrap_or_default()
            .to_owned()
    } else {
        String::new()
    };
    let harness = kennung(felder, "harness", befund).unwrap_or_default();
    if harness_art(harness).is_none() {
        befund.melde(Fehler::HarnessUnbekannt);
    }
    let route = kennung(felder, "route", befund).unwrap_or_default();
    let kunde = kunde(felder, befund);
    let projekt = projekt(felder, befund);
    let modell = modell(felder, harness, befund).unwrap_or_default();
    let arbeitsordner = ordner(felder, pfadform, befund).unwrap_or_default();
    let marker = if datei { marker(felder, befund) } else { None };
    let mut fortsetzung_von = None;
    let mut git = None;
    let mut effort = None;
    let mut name = None;
    let mut berater = None;
    if zwei {
        if datei {
            fortsetzung_von = fortsetzung(felder, &sitzung, befund);
            git = git_lesen(felder, pfadform, befund);
        }
        name = text_oder_null(felder, "name", befund);
        if name.as_deref().is_some_and(|n| !ist_name(n)) {
            befund.melde(Fehler::NameForm);
        }
        effort = text_oder_null(felder, "effort", befund);
        if let Some(wert) = effort.as_deref() {
            effort_pruefen(wert, harness, befund);
            if modell.is_empty() {
                befund.melde(Fehler::EffortOhneModell);
            }
        }
        berater = berater_lesen(felder, befund);
        if berater.is_some() && modell.is_empty() {
            befund.melde(Fehler::BeraterOhneModell);
        }
    }
    Roh {
        marker,
        sitzung,
        fortsetzung_von,
        git,
        felder: Felder {
            fassung: if zwei { 2 } else { 1 },
            harness: harness.to_owned(),
            modell: modell.to_owned(),
            route: route.to_owned(),
            kunde,
            projekt,
            arbeitsordner: arbeitsordner.to_owned(),
            effort,
            name,
            berater,
        },
    }
}

/// The optional key `berater` of version 2 (contract `modellwahl`, section 10.4): missing or `null` is no adviser; a text
/// has the form of `modell` (stage 10); any other type is stage 7.
fn berater_lesen(felder: &[(String, Wert)], befund: &mut Befund) -> Option<String> {
    match feld(felder, "berater")? {
        Wert::Null => None,
        Wert::Text(t) => {
            if !ist_modell(t) {
                befund.melde(Fehler::ModellForm);
            }
            Some(t.clone())
        }
        _ => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

/// A required key of version 2 with a text or `null`: stage 6 when missing, stage 7 for another type.
fn text_oder_null(felder: &[(String, Wert)], name: &str, befund: &mut Befund) -> Option<String> {
    match pflicht(felder, name, befund)? {
        Wert::Null => None,
        Wert::Text(t) => Some(t.clone()),
        _ => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

/// `fortsetzung_von` of a start file of version 2: a key (stage 9) other than `sitzung` (stage 9a), or `null`.
fn fortsetzung(felder: &[(String, Wert)], sitzung: &str, befund: &mut Befund) -> Option<String> {
    let alt = text_oder_null(felder, "fortsetzung_von", befund)?;
    if !einstellungen::ist_kennung(&alt) {
        befund.melde(Fehler::KennungForm);
    } else if alt == sitzung {
        befund.melde(Fehler::FortsetzungSelbst);
    }
    Some(alt)
}

/// Stage 11b (`^[a-z]{1,16}$`) and stage 13a (a value of a harness of the table) for an effort that is a text. For
/// `copilot` stage 13a also takes [`EFFORT_WEGLASSEN`] (contract 1, "Effort weglassen"); every other harness refuses it.
fn effort_pruefen(wert: &str, harness: &str, befund: &mut Befund) {
    if !ist_effort(wert) {
        befund.melde(Fehler::EffortForm);
    }
    let weglassen = harness == COPILOT_OHNE_MODELL && wert == EFFORT_WEGLASSEN;
    if harness_art(harness).is_some()
        && !weglassen
        && einstellungen::effort_werte(harness).is_none_or(|werte| !werte.contains(&wert))
    {
        befund.melde(Fehler::EffortUnbekannt);
    }
}

/// One to 16 lower-case letters `a-z`.
fn ist_effort(text: &str) -> bool {
    (1..=EFFORT_MAX).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_lowercase())
}

/// The name rule of version 2: 1 to 64 Unicode scalar values; no control character, no line or paragraph separator, no
/// direction mark and no character without width; no white space at the start or the end.
pub(crate) fn ist_name(text: &str) -> bool {
    (1..=NAME_MAX).contains(&text.chars().count())
        && !text.chars().any(|zeichen| {
            ist_steuerzeichen(zeichen)
                || matches!(
                    u32::from(zeichen),
                    0x2028 | 0x2029 | 0x202a..=0x202e | 0x2066..=0x2069 | 0x200b..=0x200f | 0xfeff
                )
        })
        && text.trim() == text
}

/// A required key: records stage 6 when it is missing.
fn pflicht<'a>(felder: &'a [(String, Wert)], name: &str, befund: &mut Befund) -> Option<&'a Wert> {
    let wert = feld(felder, name);
    if wert.is_none() {
        befund.melde(Fehler::SchluesselFehlt);
    }
    wert
}

/// A required key with a text value; records stage 7 for another type.
fn text<'a>(felder: &'a [(String, Wert)], name: &str, befund: &mut Befund) -> Option<&'a str> {
    let wert = pflicht(felder, name, befund)?;
    if let Wert::Text(t) = wert {
        Some(t)
    } else {
        befund.melde(Fehler::TypFalsch);
        None
    }
}

/// A required key with a text value of the form of a key; records stage 9.
fn kennung<'a>(felder: &'a [(String, Wert)], name: &str, befund: &mut Befund) -> Option<&'a str> {
    let t = text(felder, name, befund)?;
    if !einstellungen::ist_kennung(t) {
        befund.melde(Fehler::KennungForm);
    }
    Some(t)
}

fn fassung(felder: &[(String, Wert)], befund: &mut Befund) {
    match pflicht(felder, "fassung", befund) {
        None => {}
        Some(Wert::Ganzzahl(zahl)) if zahl == "1" || zahl == "2" => {}
        Some(Wert::Ganzzahl(_)) => befund.melde(Fehler::FassungUnbekannt),
        Some(_) => befund.melde(Fehler::TypFalsch),
    }
}

/// The customer: `null` for a session without a customer, otherwise a key (stage 9).
fn kunde(felder: &[(String, Wert)], befund: &mut Befund) -> Option<String> {
    match pflicht(felder, "kunde", befund)? {
        Wert::Null => None,
        Wert::Text(t) => {
            if !einstellungen::ist_kennung(t) {
                befund.melde(Fehler::KennungForm);
            }
            Some(t.clone())
        }
        _ => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

/// The project (addendum A85, contract 8, section 8a): optional in both forms and versions; missing or `null` is a session
/// without a project, a text must have the form of a key (stage 9). Only the form counts: no list of projects is asked.
fn projekt(felder: &[(String, Wert)], befund: &mut Befund) -> Option<String> {
    match feld(felder, "projekt")? {
        Wert::Null => None,
        Wert::Text(t) => {
            if !einstellungen::ist_kennung(t) {
                befund.melde(Fehler::KennungForm);
            }
            Some(t.clone())
        }
        _ => {
            befund.melde(Fehler::TypFalsch);
            None
        }
    }
}

/// The model: a text of stage 10. Only for `copilot` it may be missing or `null` (decision of the operator, 28.11.2026):
/// then the CLI chooses the model, and the reader keeps the empty text, which stage 10 refuses as a value.
fn modell<'a>(felder: &'a [(String, Wert)], harness: &str, befund: &mut Befund) -> Option<&'a str> {
    if harness == COPILOT_OHNE_MODELL
        && feld(felder, "modell").is_none_or(|w| matches!(w, Wert::Null))
    {
        return None;
    }
    let t = text(felder, "modell", befund)?;
    if !ist_modell(t) {
        befund.melde(Fehler::ModellForm);
    }
    Some(t)
}

fn ordner<'a>(
    felder: &'a [(String, Wert)],
    pfadform: Pfadform,
    befund: &mut Befund,
) -> Option<&'a str> {
    let t = text(felder, "arbeitsordner", befund)?;
    if !pfadform.ist_ordner(t) {
        befund.melde(Fehler::OrdnerUngueltig);
    }
    Some(t)
}

/// The optional `marker` object of the start file: stages 5 to 7 and 12.
fn marker(felder: &[(String, Wert)], befund: &mut Befund) -> Option<Marker> {
    let Wert::Objekt(objekt) = feld(felder, "marker")? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    if objekt
        .iter()
        .any(|(name, _)| !MARKER.contains(&name.as_str()))
    {
        befund.melde(Fehler::SchluesselUnbekannt);
    }
    let mut liste = Vec::new();
    match pflicht(objekt, "liste", befund) {
        Some(Wert::Liste(elemente)) => {
            for element in elemente {
                match element {
                    Wert::Text(t) => liste.push(t.clone()),
                    _ => befund.melde(Fehler::TypFalsch),
                }
            }
            let namen: Vec<&str> = liste.iter().map(String::as_str).collect();
            if !ist_marker_liste(&namen) {
                befund.melde(Fehler::MarkerForm);
            }
        }
        Some(_) => befund.melde(Fehler::TypFalsch),
        None => {}
    }
    let mut ordner = String::new();
    match pflicht(objekt, "ordner", befund) {
        Some(Wert::Text(t)) => {
            if !ist_ordner(t) {
                befund.melde(Fehler::MarkerForm);
            }
            t.clone_into(&mut ordner);
        }
        Some(_) => befund.melde(Fehler::TypFalsch),
        None => {}
    }
    Some(Marker { liste, ordner })
}

/// The optional object `git` of a start file of version 2: stages 5 to 7 and 12a. `repo` follows the path rule of the system
/// that reads the start, like `arbeitsordner`.
fn git_lesen(
    felder: &[(String, Wert)],
    pfadform: Pfadform,
    befund: &mut Befund,
) -> Option<GitAngaben> {
    let Wert::Objekt(objekt) = feld(felder, "git")? else {
        befund.melde(Fehler::TypFalsch);
        return None;
    };
    if objekt.iter().any(|(name, _)| !GIT.contains(&name.as_str())) {
        befund.melde(Fehler::SchluesselUnbekannt);
    }
    // all three are read, so that the lowest stage wins
    let repo = text(objekt, "repo", befund);
    let name = text(objekt, "name", befund);
    let grundzweig = text(objekt, "grundzweig", befund);
    let angaben = GitAngaben {
        repo: repo?.to_owned(),
        name: name?.to_owned(),
        grundzweig: grundzweig?.to_owned(),
    };
    if !pfadform.ist_ordner(&angaben.repo)
        || !ist_agentenname(&angaben.name)
        || !ist_zweig(&angaben.grundzweig)
    {
        befund.melde(Fehler::GitForm);
    }
    Some(angaben)
}

/// `[a-z0-9][a-z0-9-]{0,63}`.
fn ist_agentenname(text: &str) -> bool {
    (1..=AGENTENNAME_MAX).contains(&text.len())
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// A name of a branch as `git check-ref-format --branch` takes it, judged without git: no part is empty, begins with `.` or ends
/// with `.lock`; no `..`, no `@{`, no space and none of `~^:?*[\\`; no `-` at the start and no `.` at the end. `HEAD` is no
/// branch. Stricter than git, every control character is refused, also U+0080 to U+009F.
fn ist_zweig(text: &str) -> bool {
    text != "HEAD"
        && !text.starts_with('-')
        && !text.ends_with('.')
        && !text.contains("..")
        && !text.contains("@{")
        && !text.chars().any(|c| {
            ist_steuerzeichen(c) || matches!(c, ' ' | '~' | '^' | ':' | '?' | '*' | '[' | '\\')
        })
        && text
            .split('/')
            .all(|t| !t.is_empty() && !t.starts_with('.') && t.strip_suffix(".lock").is_none())
}

/// One to 128 characters of `A-Z a-z 0-9 . _ : / @ + -`, no space, no option.
fn ist_modell(text: &str) -> bool {
    (1..=MODELL_MAX).contains(&text.len())
        && text.bytes().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b':' | b'/' | b'@' | b'+' | b'-')
        })
}

/// An absolute, normalized path of at most 1024 bytes, with no `//`, no trailing `/`, no `.` or `..`
/// segment and no control character (U+0000 to U+001F, U+007F to U+009F).
pub(crate) fn ist_ordner(text: &str) -> bool {
    text.len() <= ORDNER_MAX
        && text.starts_with('/')
        && !text.ends_with('/')
        && !text.contains("//")
        && text
            .split('/')
            .skip(1)
            .all(|segment| segment != "." && segment != "..")
        && !text.chars().any(ist_steuerzeichen)
}

fn ist_steuerzeichen(zeichen: char) -> bool {
    let nummer = u32::from(zeichen);
    nummer <= 0x1f || (0x7f..=0x9f).contains(&nummer)
}

#[cfg(test)]
mod tests {
    use super::{
        ist_agentenname, ist_effort, ist_modell, ist_name, ist_ordner, ist_steuerzeichen, ist_zweig,
    };

    #[test]
    fn names_of_agents_are_one_plain_segment() {
        let lang = "a".repeat(64);
        for gut in ["a", "0", "a-", "agent-1", lang.as_str()] {
            assert!(ist_agentenname(gut), "{gut:?}");
        }
        let zu_lang = "a".repeat(65);
        for falsch in [
            "",
            "-a",
            "A",
            "a.b",
            "a/b",
            "a_b",
            "a b",
            "\u{e4}",
            zu_lang.as_str(),
        ] {
            assert!(!ist_agentenname(falsch), "{falsch:?}");
        }
    }

    // the answers of `git check-ref-format --branch`, apart from U+0085, which git takes
    #[test]
    fn branches_follow_the_rule_of_git() {
        for gut in [
            "main",
            "a/b",
            "a.b",
            "a@b",
            "@",
            "@a",
            "a-",
            "a.lock.b",
            "lock",
            "head",
            "a/HEAD",
            "a{b",
            "a]",
            "\u{fc}ber",
        ] {
            assert!(ist_zweig(gut), "{gut:?}");
        }
        for falsch in [
            "", "-a", "HEAD", "a..b", "a.", ".a", "a/.b", "a.lock", "a.lock/b", "/a", "a/", "a//b",
            "a b", "a~1", "a^", "a:b", "a?", "a*", "a[b", "a\\b", "a@{1}", "@{-1}", "a\nb",
            "a\u{7f}", "a\u{85}",
        ] {
            assert!(!ist_zweig(falsch), "{falsch:?}");
        }
    }

    #[test]
    fn names_follow_the_name_rule() {
        assert!(ist_name("a"));
        assert!(ist_name("Auswertung Q4"));
        assert!(ist_name(&"\u{e4}".repeat(64)));
        assert!(ist_name("a\u{a0}b"));
        assert!(!ist_name(&"\u{e4}".repeat(65)));
        assert!(!ist_name(""));
        assert!(!ist_name("   "));
        assert!(!ist_name(" a"));
        assert!(!ist_name("a "));
        assert!(!ist_name("\u{3000}a"));
        for verboten in [
            0x0, 0x9, 0xa, 0x1f, 0x7f, 0x85, 0x9f, 0x2028, 0x2029, 0x202a, 0x202e, 0x2066, 0x2069,
            0x200b, 0x200f, 0xfeff,
        ] {
            let zeichen = char::from_u32(verboten).expect("scalar value");
            assert!(!ist_name(&format!("a{zeichen}b")), "{verboten:#x}");
        }
        for erlaubt in [
            0x20, 0xa0, 0x2010, 0x2027, 0x202f, 0x2065, 0x206a, 0x200a, 0xfefe, 0xff00,
        ] {
            let zeichen = char::from_u32(erlaubt).expect("scalar value");
            assert!(ist_name(&format!("a{zeichen}b")), "{erlaubt:#x}");
        }
    }

    #[test]
    fn efforts_have_one_to_16_lower_case_letters() {
        assert!(ist_effort("a"));
        assert!(ist_effort("xhigh"));
        assert!(ist_effort(&"z".repeat(16)));
        assert!(!ist_effort(&"z".repeat(17)));
        assert!(!ist_effort(""));
        assert!(!ist_effort("High"));
        assert!(!ist_effort("--max"));
        assert!(!ist_effort("x1"));
        assert!(!ist_effort("\u{e4}"));
    }

    #[test]
    fn model_names_follow_the_character_set_and_length() {
        assert!(ist_modell("a"));
        assert!(ist_modell("qwen3:8b"));
        assert!(ist_modell("a/b@c+d-e_f.g"));
        assert!(ist_modell(&"a".repeat(128)));
        assert!(!ist_modell(""));
        assert!(!ist_modell(&"a".repeat(129)));
        assert!(!ist_modell("a b"));
        assert!(!ist_modell("a,b"));
        assert!(!ist_modell("ä"));
    }

    #[test]
    fn folders_follow_the_path_rules() {
        assert!(ist_ordner("/a"));
        assert!(ist_ordner("/a b/ä/.x/...y"));
        assert!(ist_ordner(&format!("/{}", "a".repeat(1023))));
        assert!(!ist_ordner(&format!("/{}", "a".repeat(1024))));
        assert!(!ist_ordner(""));
        assert!(!ist_ordner("/"));
        assert!(!ist_ordner("a/b"));
        assert!(!ist_ordner("/a/"));
        assert!(!ist_ordner("/a//b"));
        assert!(!ist_ordner("/a/./b"));
        assert!(!ist_ordner("/a/../b"));
        assert!(!ist_ordner("/a\nb"));
        assert!(!ist_ordner("/a\u{7f}"));
        assert!(!ist_ordner("/a\u{80}"));
        assert!(!ist_ordner("/a\u{9f}"));
        assert!(ist_ordner("/a\u{a0}"));
    }

    #[test]
    fn control_characters_are_c0_del_and_c1() {
        assert!(ist_steuerzeichen('\u{0}'));
        assert!(ist_steuerzeichen('\u{1f}'));
        assert!(!ist_steuerzeichen(' '));
        assert!(ist_steuerzeichen('\u{7f}'));
        assert!(!ist_steuerzeichen('\u{7e}'));
        assert!(ist_steuerzeichen('\u{80}'));
        assert!(ist_steuerzeichen('\u{9f}'));
        assert!(!ist_steuerzeichen('\u{a0}'));
    }
}
