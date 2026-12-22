//! Part b: rooms and roles from Forgejo, and the rule R (contract `braind`, sections 3 and 4).
//!
//! Owned by part b alone. The rule R uses only `datentor` (`darf_person`, `lesen_person`) and adds the check of the room (R1)
//! and of the customer room of a chat; it never computes a reading class itself. The floor of the cloud (R3) is held by the
//! own rule `cloud_boden` (a cloud route sees no customer data and no unit of the highest class, also with a release of
//! contract 3, D11), which does not rest on `darf`; the tests pin it.

pub mod forgejo;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use datentor::Einheit as TorEinheit;
use datentor::person::Person;
use datentor::{Art, Grund, Vorgabe};

use crate::schreiben::Stelle;
use crate::typen::{Feldwert, Geheim, Verweis, grenzen};
use crate::{
    Einheit, Fehlercode, Konfig, Lage, Notiz, PersonSicht, Rechte, Rolle, Sitzungsdaten,
    Startfehler, Urteil, Weise,
};
use forgejo::{Repo, Tokens};

/// The role from the field `permissions` of a repository (section 3.3, finding 0r): only an explicit `true` gives a
/// right; a missing field, a value that is no object and a text `"true"` give none.
#[must_use]
pub fn rolle_aus(permissions: Option<&serde_json::Value>) -> Option<Rolle> {
    let p = permissions?.as_object()?;
    let wahr = |feld: &str| p.get(feld) == Some(&serde_json::Value::Bool(true));
    if wahr("admin") {
        Some(Rolle::Admin)
    } else if wahr("push") {
        Some(Rolle::Schreiben)
    } else if wahr("pull") {
        Some(Rolle::Lesen)
    } else {
        None
    }
}

/// Whether `s` has the key form `^[a-z0-9][a-z0-9._-]{0,63}$`.
#[must_use]
pub fn schluessel_form(s: &str) -> bool {
    let b = s.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    b.len() <= 64
        && (erstes.is_ascii_lowercase() || erstes.is_ascii_digit())
        && rest.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-')
        })
}

/// Whether `s` is a pseudonym: `ps_` and 32 lower hex digits.
#[must_use]
pub fn pseudonym_form(s: &str) -> bool {
    s.strip_prefix("ps_").is_some_and(|h| {
        h.len() == 32
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

/// The form of a path in a room (contract `schreibtor`, 3.1): at most 512 bytes, segments separated by `/`, none empty, none
/// starting with `.`, no control character (C0, DEL and C1, as `char::is_control`; the same test as the form of the
/// route), no backslash. A note ends in `.md`; a file ends in one of the allowed endings.
#[must_use]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "a note ends in exactly `.md` (contract schreibtor 3.1); `X.MD` is no note path and is refused"
)]
pub fn pfad_gut(pfad: &str, notiz: bool) -> bool {
    if pfad.is_empty() || pfad.len() > 512 || pfad.contains('\\') {
        return false;
    }
    let segmente_gut = pfad
        .split('/')
        .all(|t| !t.is_empty() && !t.starts_with('.') && !t.chars().any(char::is_control));
    if !segmente_gut {
        return false;
    }
    if notiz {
        pfad.ends_with(".md")
    } else {
        crate::schreiben::hochladen::endung_bekannt(pfad)
    }
}

// --- the front matter of a note ----------------------------------------------------------------------------------------

/// The reader follows the one of the search (`rangkern`, `notiz-kern`): leading blocks between `---` lines are merged, the
/// last line `key: value` wins, a value that is a list, a mapping, a number or a truth value is not a text. Where the
/// reader is unsure it takes the stricter reading, which blocks.
fn ist_umbruch(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r'
            | '\u{b}'
            | '\u{c}'
            | '\u{1c}'
            | '\u{1d}'
            | '\u{1e}'
            | '\u{85}'
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Whitespace as the search reader takes it.
fn ist_leer(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// The text without surrounding whitespace.
fn strip(s: &str) -> &str {
    s.trim_matches(ist_leer)
}

/// The lines of a text, split at every line break of the search reader.
fn zeilen(s: &str) -> Vec<&str> {
    let mut aus = Vec::new();
    let mut start = 0;
    for (i, c) in s.char_indices() {
        if ist_umbruch(c) {
            aus.push(&s[start..i]);
            start = i + c.len_utf8();
        }
    }
    if start < s.len() {
        aus.push(&s[start..]);
    }
    aus
}

/// The text with `\r\n` and `\r` turned into `\n`, as the search reads a file.
fn normal(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// `key: value` at the start of a line: the key and the value after the separator.
fn schluessel_zeile(zeile: &str) -> Option<(&str, &str)> {
    let laenge = zeile
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(zeile.len());
    if laenge == 0 {
        return None;
    }
    let wert = zeile[laenge..].strip_prefix(':')?;
    Some((&zeile[..laenge], wert.trim_start_matches(ist_leer)))
}

/// Cuts a trailing comment: from the first whitespace run of at least two characters that is followed by `#`.
fn kommentar_ab(s: &str) -> &str {
    let mut lauf = 0;
    let mut lauf_start = 0;
    for (i, c) in s.char_indices() {
        if ist_leer(c) {
            if lauf == 0 {
                lauf_start = i;
            }
            lauf += 1;
        } else {
            if c == '#' && lauf >= 2 {
                return &s[..lauf_start];
            }
            lauf = 0;
        }
    }
    s
}

/// The escapes `\n \t \r \" \\` of a double-quoted scalar; any other backslash stays.
fn entmasken(innen: &str) -> String {
    let mut aus = String::with_capacity(innen.len());
    let mut zeichen = innen.chars().peekable();
    while let Some(c) = zeichen.next() {
        if c == '\\' {
            let ersatz = match zeichen.peek() {
                Some('n') => Some('\n'),
                Some('t') => Some('\t'),
                Some('r') => Some('\r'),
                Some('"') => Some('"'),
                Some('\\') => Some('\\'),
                _ => None,
            };
            if let Some(e) = ersatz {
                zeichen.next();
                aus.push(e);
                continue;
            }
        }
        aus.push(c);
    }
    aus
}

/// The text of one scalar: quotes removed, escapes of a double-quoted text resolved.
fn skalar(roh: &str) -> String {
    let s = strip(roh);
    if let Some(innen) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        return entmasken(innen);
    }
    if let Some(innen) = s.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        return innen.replace("''", "'");
    }
    strip(s.trim_matches(['"', '\''])).to_owned()
}

/// The first block of `kandidat` as content and the offset behind its closing line.
fn erster_block(kandidat: &str) -> Option<(&str, usize)> {
    let innen = kandidat
        .strip_prefix("---")?
        .trim_start_matches([' ', '\t'])
        .strip_prefix('\n')?;
    for (i, _) in innen.match_indices('\n') {
        let Some(danach) = innen[i + 1..].strip_prefix("---") else {
            continue;
        };
        let danach = danach.trim_start_matches([' ', '\t']);
        if danach.is_empty() || danach.starts_with('\n') {
            let verbraucht = usize::from(!danach.is_empty());
            return Some((&innen[..i], kandidat.len() - danach.len() + verbraucht));
        }
    }
    None
}

/// Whether the first line of the block that is neither empty nor a comment is `key: value`.
fn sieht_aus_wie_yaml(block: &str) -> bool {
    zeilen(block)
        .into_iter()
        .find(|z| !strip(z).is_empty() && !strip(z).starts_with('#'))
        .is_some_and(|z| schluessel_zeile(z).is_some())
}

/// The leading blocks without delimiters, and the text behind them. Byte order marks and empty lines before a block are
/// skipped; reading and writing a note both split it here, so they see the same front matter.
fn bloecke_teilen(text: &str) -> (Vec<&str>, &str) {
    let mut rest = text;
    let mut bloecke = Vec::new();
    loop {
        let kandidat = rest.trim_start_matches(['\u{feff}', '\n']);
        match erster_block(kandidat) {
            Some((block, ende)) if sieht_aus_wie_yaml(block) => {
                bloecke.push(block);
                rest = &kandidat[ende..];
            }
            _ => return (bloecke, rest),
        }
    }
}

/// A value as the front matter holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Roh {
    Fehlt,
    Text(String),
    Anderes,
}

/// The last line of a key, with the information whether lines continue it.
struct Letzte {
    wert: String,
    fortsetzung: bool,
}

/// The last line `key: value` of `schluessel` over all blocks.
fn letzte_zeile(bloecke: &[&str], schluessel: &str) -> Option<Letzte> {
    let mut letzte: Option<Letzte> = None;
    for block in bloecke {
        let mut aktuell = false;
        for zeile in zeilen(block) {
            let s = strip(zeile);
            if s.is_empty() || s.starts_with('#') {
                continue;
            }
            if aktuell && matches!(zeile.chars().next(), Some(' ' | '\t' | '-')) {
                if let Some(l) = letzte.as_mut() {
                    l.fortsetzung = true;
                }
                continue;
            }
            if let Some((name, wert)) = schluessel_zeile(zeile) {
                aktuell = name == schluessel;
                if aktuell {
                    letzte = Some(Letzte {
                        wert: strip(kommentar_ab(wert)).to_owned(),
                        fortsetzung: false,
                    });
                }
            } else {
                aktuell = false;
            }
        }
    }
    letzte
}

/// Whether a plain scalar is a YAML number.
fn ist_zahl(text: &str) -> bool {
    let ohne_vorzeichen = text.strip_prefix(['-', '+']).unwrap_or(text);
    if matches!(ohne_vorzeichen, ".inf" | ".Inf" | ".INF")
        || matches!(text, ".nan" | ".NaN" | ".NAN")
    {
        return true;
    }
    if let Some(hex) = text.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(okt) = text.strip_prefix("0o") {
        return !okt.is_empty() && okt.bytes().all(|b| matches!(b, b'0'..=b'7'));
    }
    let (mantisse, exponent) = match ohne_vorzeichen.find(['e', 'E']) {
        Some(i) => (&ohne_vorzeichen[..i], Some(&ohne_vorzeichen[i + 1..])),
        None => (ohne_vorzeichen, None),
    };
    if let Some(e) = exponent {
        let ziffern = e.strip_prefix(['-', '+']).unwrap_or(e);
        if ziffern.is_empty() || !ziffern.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    let nur_ziffern = |teil: &str| teil.bytes().all(|b| b.is_ascii_digit());
    match mantisse.split_once('.') {
        None => !mantisse.is_empty() && nur_ziffern(mantisse),
        Some((ganz, bruch)) => {
            (!ganz.is_empty() || !bruch.is_empty()) && nur_ziffern(ganz) && nur_ziffern(bruch)
        }
    }
}

/// The raw value of a field. A value that has no value (`key:`, `null`, `~`) is [`Roh::Fehlt`]; a list, a mapping, a
/// number, a truth value or a value that other lines continue is [`Roh::Anderes`].
fn roh_aus(letzte: Option<&Letzte>) -> Roh {
    let Some(l) = letzte else {
        return Roh::Fehlt;
    };
    if l.fortsetzung {
        return Roh::Anderes;
    }
    let w = l.wert.as_str();
    if w.is_empty() {
        return Roh::Fehlt;
    }
    if w.starts_with(['"', '\'']) {
        return Roh::Text(skalar(w));
    }
    let wahrheit = matches!(w, "true" | "True" | "TRUE" | "false" | "False" | "FALSE");
    if w.starts_with(['{', '[']) || wahrheit || ist_zahl(w) {
        return Roh::Anderes;
    }
    if matches!(w, "null" | "Null" | "NULL" | "~") {
        return Roh::Fehlt;
    }
    Roh::Text(skalar(w))
}

/// The field as the rights see it.
fn feldwert(roh: Roh) -> Feldwert {
    match roh {
        Roh::Fehlt => Feldwert::Fehlt,
        Roh::Text(t) => Feldwert::Text(t),
        Roh::Anderes => Feldwert::KeinText,
    }
}

/// What the rights read of a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gelesen {
    /// The field `datenklasse`.
    pub klasse: Feldwert,
    /// The field `kunde`.
    pub kunde: Feldwert,
    /// The field `status`, `aktiv` when missing or no text.
    pub status: String,
    /// The successors from the field `abgeloest_durch` (a flow list of objects with `raum` and `pfad`), unfiltered.
    pub nachfolger: Vec<Verweis>,
    /// The text behind the front matter, with the line ends of the search reader.
    pub inhalt: String,
}

/// The successors from a flow list `[{"raum": "…", "pfad": "…"}]`; anything else gives none (a list that cannot be read shows
/// no successor, which only withholds).
fn nachfolger_aus(letzte: Option<&Letzte>) -> Vec<Verweis> {
    let Some(l) = letzte.filter(|l| !l.fortsetzung && l.wert.starts_with('[')) else {
        return Vec::new();
    };
    let Ok(serde_json::Value::Array(liste)) = serde_json::from_str::<serde_json::Value>(&l.wert)
    else {
        return Vec::new();
    };
    liste
        .iter()
        .filter_map(|e| {
            let raum = e.get("raum")?.as_str()?;
            let pfad = e.get("pfad")?.as_str()?;
            Some(Verweis {
                raum: raum.to_owned(),
                pfad: pfad.to_owned(),
            })
        })
        .collect()
}

/// Whether the text behind the good blocks opens a front matter that cannot be read. A closed block that holds only comments and
/// empty lines is no such front matter: it has no field, and the text behind it is looked at in the same way.
fn kopf_unlesbar(mut text: &str) -> bool {
    let leer_oder_kommentar = |zeile: &str| {
        zeilen(zeile)
            .iter()
            .all(|z| strip(z).is_empty() || strip(z).starts_with('#'))
    };
    loop {
        text = text.trim_start_matches(|c| c == '\u{feff}' || ist_leer(c));
        let Some(kopf) = text.strip_prefix("---") else {
            return false;
        };
        let Some((erste, mut rest)) = kopf.split_once('\n') else {
            return true;
        };
        if !strip(erste).is_empty() || rest.starts_with("---") {
            return true;
        }
        loop {
            if rest.is_empty() {
                return true;
            }
            let (zeile, danach) = rest.split_once('\n').unwrap_or((rest, ""));
            rest = danach;
            if zeile
                .strip_prefix("---")
                .is_some_and(|z| strip(z).is_empty())
            {
                break;
            }
            if !leer_oder_kommentar(zeile) {
                return true;
            }
        }
        text = rest;
    }
}

/// Reads a note. `None` for bytes that are no UTF-8 text and for a text that opens a front matter which cannot be read: one
/// without an end, or one whose first line is no `key: value`. Its class and its customer are unknown, so the default level
/// must not stand in for them (contract, section 4.1.1).
#[must_use]
pub fn lesen_notiz(roh: &[u8]) -> Option<Gelesen> {
    let text = normal(std::str::from_utf8(roh).ok()?);
    let (bloecke, inhalt) = bloecke_teilen(&text);
    if kopf_unlesbar(inhalt) {
        return None;
    }
    let klasse = feldwert(roh_aus(letzte_zeile(&bloecke, "datenklasse").as_ref()));
    let kunde = feldwert(roh_aus(letzte_zeile(&bloecke, "kunde").as_ref()));
    let status = match roh_aus(letzte_zeile(&bloecke, "status").as_ref()) {
        Roh::Text(t) if !t.is_empty() => t,
        _ => "aktiv".to_owned(),
    };
    let nachfolger = nachfolger_aus(letzte_zeile(&bloecke, "abgeloest_durch").as_ref());
    Some(Gelesen {
        klasse,
        kunde,
        status,
        nachfolger,
        inhalt: inhalt.to_owned(),
    })
}

/// Whether a text opens a front matter block at its start, behind byte order marks and whitespace.
#[must_use]
pub fn beginnt_mit_block(text: &str) -> bool {
    text.trim_start_matches(|c| c == '\u{feff}' || ist_leer(c))
        .starts_with("---")
}

/// Builds the bytes of a note with the class and the customer the gate gave.
///
/// `bestand` is the old text of the note (`None` for a new note), `inhalt` the new text behind the front matter (`None` keeps
/// the old one). The old front matter is kept except for the lines of `datenklasse` and `kunde` (with the lines that continue
/// them); every leading block becomes one block, and the two lines stand last, so no other line of the front matter can
/// override them. The text behind the front matter must not open a block of its own. Returns `None` if that fails or the
/// result does not read back as the class and the customer asked for (fail closed).
#[must_use]
pub fn notiz_bauen(
    bestand: Option<&str>,
    inhalt: Option<&str>,
    klasse: &str,
    kunde: Option<&str>,
) -> Option<String> {
    let alt = bestand.map(normal);
    let (bloecke, alter_text) = match &alt {
        Some(a) => bloecke_teilen(a),
        None => (Vec::new(), ""),
    };
    let neuer_text = inhalt.unwrap_or(alter_text);
    if inhalt.is_some() && beginnt_mit_block(neuer_text) {
        return None;
    }
    let mut aus = String::from("---\n");
    for block in &bloecke {
        let mut aktuell = false;
        let mut weg = false;
        for zeile in zeilen(block) {
            let s = strip(zeile);
            if s.is_empty() || s.starts_with('#') {
                aus.push_str(zeile);
                aus.push('\n');
                continue;
            }
            if aktuell && matches!(zeile.chars().next(), Some(' ' | '\t' | '-')) {
                if !weg {
                    aus.push_str(zeile);
                    aus.push('\n');
                }
                continue;
            }
            if let Some((name, _)) = schluessel_zeile(zeile) {
                aktuell = true;
                weg = matches!(name, "datenklasse" | "kunde");
            } else {
                aktuell = false;
                weg = false;
            }
            if !weg {
                aus.push_str(zeile);
                aus.push('\n');
            }
        }
    }
    aus.push_str("datenklasse: ");
    aus.push_str(&serde_json::to_string(klasse).ok()?);
    aus.push('\n');
    if let Some(k) = kunde {
        aus.push_str("kunde: ");
        aus.push_str(&serde_json::to_string(k).ok()?);
        aus.push('\n');
    }
    aus.push_str("---\n");
    aus.push_str(neuer_text);
    let gelesen = lesen_notiz(aus.as_bytes())?;
    let kunde_erwartet = kunde.map_or(Feldwert::Fehlt, |k| Feldwert::Text(k.to_owned()));
    (gelesen.klasse == Feldwert::Text(klasse.to_owned()) && gelesen.kunde == kunde_erwartet)
        .then_some(aus)
}

// --- the rule R without Forgejo ----------------------------------------------------------------------------------------

/// The groups of the settings that name the pseudonym.
fn gruppen_von<'a>(lage: &'a Lage, pseudonym: &str) -> Vec<&'a str> {
    lage.gruppen
        .iter()
        .filter(|g| g.mitglieder.iter().any(|m| m == pseudonym))
        .map(|g| g.schluessel.as_str())
        .collect()
}

/// R2 and R3 for a unit whose room R1 allows: the code of the reason that blocks it, or `None` when it goes free. A customer
/// that is no key blocks on every way (`kunde-ohne-eintrag`); a unit whose class is no class blocks
/// (`einheit-ohne-klasse`). Without a route the unit goes to the person alone (`lesen_person`), with a route into the
/// context of a model (`darf_person`, including the safe default of the cloud).
#[must_use]
pub fn sperre_person(
    lage: &Lage,
    person: &PersonSicht,
    einheit: &Einheit,
    weise: &Weise,
) -> Option<&'static str> {
    let kunde: Option<&str> = match &einheit.kunde {
        Feldwert::Fehlt => None,
        Feldwert::Text(t) => Some(t.as_str()),
        Feldwert::KeinText => Some(""),
    };
    if kunde.is_some_and(|k| !schluessel_form(k)) {
        return Some(Grund::KundeOhneEintrag.code());
    }
    // reading in: a unit without a class gets the `vorgabestufe` here (A35), never in the gate, which blocks a unit without a
    // class (contract 3, addendum of 18.12.2026)
    let klasse: Option<&str> = match &einheit.klasse {
        Feldwert::Fehlt => Some(lage.vorgabe.vorgabestufe()),
        Feldwert::Text(t) => Some(t.as_str()),
        Feldwert::KeinText => Some(""),
    };
    let gruppen = gruppen_von(lage, &person.pseudonym);
    let p = Person {
        nutzer: Some(person.pseudonym.as_str()),
        gruppen: &gruppen,
    };
    let e = TorEinheit { klasse };
    let antwort = match weise {
        Weise::Lesen => {
            datentor::person::lesen_person(&lage.vorgabe, &lage.personen, &e, kunde, &p)
        }
        Weise::Chat { route, .. } => datentor::person::darf_person(
            &lage.vorgabe,
            &lage.personen,
            &e,
            Some(route.as_str()),
            kunde,
            &p,
        ),
    };
    if !antwort.darf() {
        return Some(antwort.grund.code());
    }
    // R3 as a rule of its own: whatever `darf` said, the floor of the cloud holds.
    if let Weise::Chat { route, .. } = weise
        && cloud_boden(&lage.vorgabe, route, klasse, kunde)
    {
        return Some(Grund::KundendatenAnCloud.code());
    }
    None
}

/// R3, the floor of the cloud: whether a unit may not go to this route whatever the release of contract 3 says. A unit of a
/// customer and a unit of the highest class never go to a route of the kind cloud; a route that the settings do not know, and
/// a class that the settings do not know, block too. The check does not rest on the safe default of `darf` (D16).
#[must_use]
pub fn cloud_boden(v: &Vorgabe, route: &str, klasse: Option<&str>, kunde: Option<&str>) -> bool {
    let Some(r) = v.route(route) else {
        return true;
    };
    if r.art != Art::Cloud {
        return false;
    }
    if kunde.is_some() {
        return true;
    }
    match v.rang(klasse.unwrap_or_else(|| v.vorgabestufe())) {
        None => true,
        Some(rang) => rang + 1 >= v.klassen().len(),
    }
}

/// R2 and R3 as a verdict: [`Urteil::Frei`] or [`Urteil::Gesperrt`].
#[must_use]
pub fn urteil_person(
    lage: &Lage,
    person: &PersonSicht,
    einheit: &Einheit,
    weise: &Weise,
) -> Urteil {
    if sperre_person(lage, person, einheit, weise).is_some() {
        Urteil::Gesperrt
    } else {
        Urteil::Frei
    }
}

// --- the rights through Forgejo ----------------------------------------------------------------------------------------

/// A room of a person: the name in the browser, the repository in Forgejo and the role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaumEintrag {
    /// The name of the room: the name of the repository without its owner.
    pub raum: String,
    /// `owner/name` in Forgejo.
    pub voll_name: String,
    /// The role of the person.
    pub rolle: Rolle,
}

/// The rooms from the repositories. A repository without a role is no room. Two repositories of different owners with the
/// same name are no rooms (the name would not say which one is meant); the same repository twice has the lower role.
fn eintraege_bauen(repos: Vec<Repo>) -> Vec<RaumEintrag> {
    let mut je_name: BTreeMap<String, Vec<(String, Option<Rolle>)>> = BTreeMap::new();
    for r in repos {
        let kurz = r
            .voller_name
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        let rolle = rolle_aus(r.permissions.as_ref());
        je_name
            .entry(kurz)
            .or_default()
            .push((r.voller_name, rolle));
    }
    let mut aus = Vec::new();
    for (kurz, liste) in je_name {
        let Some((voll, _)) = liste.first() else {
            continue;
        };
        if !forgejo::name_gut(&kurz) || liste.iter().any(|(v, _)| v != voll) {
            continue;
        }
        let mut rolle = liste.first().and_then(|(_, r)| *r);
        for (_, r) in &liste {
            rolle = match (rolle, *r) {
                (Some(a), Some(b)) => Some(a.min(b)),
                _ => None,
            };
        }
        if let Some(rolle) = rolle {
            aus.push(RaumEintrag {
                raum: kurz,
                voll_name: voll.clone(),
                rolle,
            });
        }
    }
    aus
}

/// The roles of one person, with the time they were read.
struct Zwischen {
    stand: Instant,
    eintraege: Vec<RaumEintrag>,
}

/// The tokens a session has now (they change on a refresh).
struct Tokenpaar {
    zugriff: Geheim,
    auffrischen: Geheim,
}

/// What `ForgejoRaeume` keeps in memory.
#[derive(Default)]
struct Zustand {
    /// Raised on every event of a room; a list read before it is not stored.
    epoche: u64,
    rollen: HashMap<String, Zwischen>,
    /// Keyed by the token the session began with.
    tokens: HashMap<String, Tokenpaar>,
}

/// The most persons whose roles are held, and the most sessions with a refreshed token.
const MAX_MERKER: usize = 10_000;

/// How long the roles of a person stay valid.
const ROLLEN_FRIST: Duration = Duration::from_secs(grenzen::ROLLEN_S);

/// The rights through Forgejo with the token of the person; the roles of a person stay valid for 60 s.
pub struct ForgejoRaeume {
    /// The client of Forgejo.
    pub forgejo: Box<dyn forgejo::Forgejo>,
    stelle: Arc<dyn Stelle>,
    uhr: Box<dyn Fn() -> Instant + Send + Sync>,
    zustand: Mutex<Zustand>,
}

impl ForgejoRaeume {
    /// Builds the rights from the client of Forgejo and the decision point (it gives the pseudonym of a sign-in name).
    #[must_use]
    pub fn neu(forgejo: Box<dyn forgejo::Forgejo>, stelle: Arc<dyn Stelle>) -> Self {
        Self {
            forgejo,
            stelle,
            uhr: Box::new(Instant::now),
            zustand: Mutex::new(Zustand::default()),
        }
    }

    /// Builds the rights with the real client of Forgejo from the configuration: the base on the loopback, the client, and
    /// the client secret from its file (the mode of the file is checked by the caller). The return address is
    /// `<ursprung>/anmelden/rueckruf`. The caller shares the result as `Arc<ForgejoRaeume>` with the write path.
    ///
    /// # Errors
    ///
    /// [`Startfehler::KonfigUngueltig`] when the base is no loopback address, the client is empty, or the file of the secret
    /// cannot be read or holds no text.
    pub fn aus_konfig(konfig: &Konfig, stelle: Arc<dyn Stelle>) -> Result<Self, Startfehler> {
        let geheimnis = std::fs::read_to_string(&konfig.client_geheimnis_datei)
            .map_err(|_| Startfehler::KonfigUngueltig)?;
        let geheimnis = geheimnis.trim();
        if geheimnis.is_empty() {
            return Err(Startfehler::KonfigUngueltig);
        }
        let client = forgejo::ForgejoHttp::neu(
            &konfig.forgejo_basis,
            &konfig.client_id,
            Geheim::neu(geheimnis.to_owned()),
            &format!("{}/anmelden/rueckruf", konfig.ursprung),
        )
        .ok_or(Startfehler::KonfigUngueltig)?;
        Ok(Self::neu(Box::new(client), stelle))
    }

    /// Replaces the clock; the tests of the 60 seconds use it.
    #[must_use]
    pub fn mit_uhr(mut self, uhr: Box<dyn Fn() -> Instant + Send + Sync>) -> Self {
        self.uhr = uhr;
        self
    }

    fn sperre(&self) -> MutexGuard<'_, Zustand> {
        self.zustand.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets what is held for a session that ends: its refreshed tokens and the roles of the person.
    pub fn sitzung_vergessen(&self, sitzung: &Sitzungsdaten) {
        let mut z = self.sperre();
        z.tokens.remove(sitzung.token.offen());
        z.rollen.remove(sitzung.person.kennung.as_str());
    }

    /// The tokens a session has now.
    fn aktuell(&self, sitzung: &Sitzungsdaten) -> (Geheim, Geheim) {
        let z = self.sperre();
        match z.tokens.get(sitzung.token.offen()) {
            Some(p) => (p.zugriff.clone(), p.auffrischen.clone()),
            None => (sitzung.token.clone(), sitzung.auffrischen.clone()),
        }
    }

    /// Holds the refreshed tokens of a session.
    fn merken(&self, sitzung: &Sitzungsdaten, neu: &Tokens) {
        let mut z = self.sperre();
        let schluessel = sitzung.token.offen().to_owned();
        if z.tokens.len() >= MAX_MERKER && !z.tokens.contains_key(&schluessel) {
            z.tokens.clear();
        }
        z.tokens.insert(
            schluessel,
            Tokenpaar {
                zugriff: neu.zugriff.clone(),
                auffrischen: neu.auffrischen.clone(),
            },
        );
    }

    /// Runs `f` with the token of the person. When Forgejo says the token has expired, the refresh token gets a new one and
    /// `f` runs once more; when that fails too, the session is over ([`Fehlercode::AnmeldungAbgelaufen`]).
    ///
    /// # Errors
    ///
    /// The error of `f`, or of the refresh.
    pub fn mit_token<T>(
        &self,
        sitzung: &Sitzungsdaten,
        mut f: impl FnMut(&Geheim) -> Result<T, Fehlercode>,
    ) -> Result<T, Fehlercode> {
        let (zugriff, auffrischen) = self.aktuell(sitzung);
        match f(&zugriff) {
            Err(Fehlercode::AnmeldungAbgelaufen) => {
                let neu = self.forgejo.auffrischen(&auffrischen)?;
                self.merken(sitzung, &neu);
                f(&neu.zugriff)
            }
            r => r,
        }
    }

    /// The rooms of the person with a role; a list older than 60 s is read anew, a list that cannot be read is an error.
    fn eintraege(&self, sitzung: &Sitzungsdaten) -> Result<Vec<RaumEintrag>, Fehlercode> {
        let jetzt = (self.uhr)();
        let kennung = &sitzung.person.kennung;
        let epoche = {
            let z = self.sperre();
            if let Some(zw) = z.rollen.get(kennung.as_str())
                && jetzt.saturating_duration_since(zw.stand) < ROLLEN_FRIST
            {
                return Ok(zw.eintraege.clone());
            }
            z.epoche
        };
        let repos = self.mit_token(sitzung, |t| self.forgejo.repos(t))?;
        let liste = eintraege_bauen(repos);
        let mut z = self.sperre();
        if z.epoche == epoche {
            if z.rollen.len() >= MAX_MERKER && !z.rollen.contains_key(kennung.as_str()) {
                z.rollen.clear();
            }
            z.rollen.insert(
                kennung.clone(),
                Zwischen {
                    stand: jetzt,
                    eintraege: liste.clone(),
                },
            );
        }
        Ok(liste)
    }

    /// The room with its repository and role, or `None` when the person has no role in it.
    ///
    /// # Errors
    ///
    /// As [`Rechte::raeume`].
    pub fn raum(
        &self,
        sitzung: &Sitzungsdaten,
        raum: &str,
    ) -> Result<Option<RaumEintrag>, Fehlercode> {
        Ok(self
            .eintraege(sitzung)?
            .into_iter()
            .find(|e| e.raum == raum))
    }
}

/// The outcome of the rule R for one unit.
enum Einstufung {
    Frei,
    /// R2 or R3 blocks it, with the code of the reason.
    Gesperrt(&'static str),
    Unsichtbar,
}

impl ForgejoRaeume {
    /// The rule R: R1 (the room), the customer room of a chat, then R2 and R3.
    fn einstufen(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Einstufung, Fehlercode> {
        // R1: no role, no room; the unit does not exist for the person.
        if self.rolle(sitzung, &einheit.raum)?.is_none() {
            return Ok(Einstufung::Unsichtbar);
        }
        // A chat is bound to one customer: a unit of another customer belongs to another customer room (A53).
        if let Weise::Chat { kunde, .. } = weise
            && let Feldwert::Text(k) = &einheit.kunde
            && kunde.as_deref() != Some(k.as_str())
        {
            return Ok(Einstufung::Unsichtbar);
        }
        Ok(sperre_person(lage, &sitzung.person, einheit, weise)
            .map_or(Einstufung::Frei, Einstufung::Gesperrt))
    }
}

impl Rechte for ForgejoRaeume {
    fn anmelden(
        &self,
        lage: &Lage,
        code: &str,
        verifier: &str,
    ) -> Result<Sitzungsdaten, Fehlercode> {
        let tokens = self.forgejo.tausche(code, verifier)?;
        let name = self
            .forgejo
            .anmeldename(&tokens.zugriff)
            .map_err(|e| match e {
                Fehlercode::AnmeldungAbgelaufen => Fehlercode::ForgejoFehler,
                andere => andere,
            })?;
        let kennung = kennung_aus(&name).ok_or(Fehlercode::KontoForm)?;
        let pseudonym = self.stelle.pseudonym(&kennung)?;
        if !pseudonym_form(&pseudonym) {
            return Err(Fehlercode::StelleStumm);
        }
        let gruppen = gruppen_von(lage, &pseudonym)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let admin = lage.admins.contains(&pseudonym);
        Ok(Sitzungsdaten {
            person: PersonSicht {
                kennung,
                pseudonym,
                gruppen,
                admin,
            },
            token: tokens.zugriff,
            auffrischen: tokens.auffrischen,
        })
    }

    fn leseklasse(&self, lage: &Lage, person: &PersonSicht) -> Option<String> {
        // The groups come from the settings as they are now, not from the session: a person removed from a group loses its
        // class with the next request.
        let gruppen = gruppen_von(lage, &person.pseudonym);
        let p = Person {
            nutzer: Some(person.pseudonym.as_str()),
            gruppen: &gruppen,
        };
        lage.personen.leseklasse(&p).map(str::to_owned)
    }

    fn raeume(&self, sitzung: &Sitzungsdaten) -> Result<Vec<(String, Rolle)>, Fehlercode> {
        Ok(self
            .eintraege(sitzung)?
            .into_iter()
            .map(|e| (e.raum, e.rolle))
            .collect())
    }

    fn rolle(&self, sitzung: &Sitzungsdaten, raum: &str) -> Result<Option<Rolle>, Fehlercode> {
        Ok(self.raum(sitzung, raum)?.map(|e| e.rolle))
    }

    fn pruefe(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Urteil, Fehlercode> {
        Ok(match self.einstufen(lage, sitzung, einheit, weise)? {
            Einstufung::Frei => Urteil::Frei,
            Einstufung::Gesperrt(_) => Urteil::Gesperrt,
            Einstufung::Unsichtbar => Urteil::Unsichtbar,
        })
    }

    fn sperrgrund(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        einheit: &Einheit,
        weise: &Weise,
    ) -> Result<Option<String>, Fehlercode> {
        Ok(match self.einstufen(lage, sitzung, einheit, weise)? {
            Einstufung::Gesperrt(grund) => Some(grund.to_owned()),
            Einstufung::Frei | Einstufung::Unsichtbar => None,
        })
    }

    fn notiz(&self, sitzung: &Sitzungsdaten, raum: &str, pfad: &str) -> Result<Notiz, Fehlercode> {
        if !pfad_gut(pfad, true) {
            return Err(Fehlercode::NichtGefunden);
        }
        let eintrag = self.raum(sitzung, raum)?.ok_or(Fehlercode::NichtGefunden)?;
        let roh = self
            .mit_token(sitzung, |t| self.forgejo.datei(t, &eintrag.voll_name, pfad))?
            .ok_or(Fehlercode::NichtGefunden)?;
        let Some(gelesen) = lesen_notiz(&roh) else {
            if std::str::from_utf8(&roh).is_err() {
                return Err(Fehlercode::NichtGefunden);
            }
            // A front matter that cannot be read: neither field is a text, so R blocks the note on every way
            // (`einheit-ohne-klasse`) and the log counts it. Its text stays out.
            return Ok(Notiz {
                einheit: Einheit {
                    raum: raum.to_owned(),
                    pfad: pfad.to_owned(),
                    klasse: Feldwert::KeinText,
                    kunde: Feldwert::KeinText,
                },
                roh,
                inhalt: String::new(),
                status: "aktiv".to_owned(),
                abgeloest_durch: Vec::new(),
            });
        };
        Ok(Notiz {
            einheit: Einheit {
                raum: raum.to_owned(),
                pfad: pfad.to_owned(),
                klasse: gelesen.klasse,
                kunde: gelesen.kunde,
            },
            roh,
            inhalt: gelesen.inhalt,
            status: gelesen.status,
            abgeloest_durch: gelesen.nachfolger,
        })
    }

    fn datei(
        &self,
        lage: &Lage,
        sitzung: &Sitzungsdaten,
        raum: &str,
        pfad: &str,
    ) -> Result<Vec<u8>, Fehlercode> {
        if !pfad_gut(pfad, false) {
            return Err(Fehlercode::NichtGefunden);
        }
        let eintrag = self.raum(sitzung, raum)?.ok_or(Fehlercode::NichtGefunden)?;
        let roh = self
            .mit_token(sitzung, |t| self.forgejo.datei(t, &eintrag.voll_name, pfad))?
            .ok_or(Fehlercode::NichtGefunden)?;
        // The class and the customer of a file are those of its companion note; without one the file has the default level.
        let begleit = crate::schreiben::hochladen::begleitnotiz(pfad);
        let (klasse, kunde) = match self.mit_token(sitzung, |t| {
            self.forgejo.datei(t, &eintrag.voll_name, &begleit)
        })? {
            Some(b) => {
                let g = lesen_notiz(&b).ok_or(Fehlercode::NichtGefunden)?;
                (g.klasse, g.kunde)
            }
            None => (Feldwert::Fehlt, Feldwert::Fehlt),
        };
        let einheit = Einheit {
            raum: raum.to_owned(),
            pfad: pfad.to_owned(),
            klasse,
            kunde,
        };
        match sperre_person(lage, &sitzung.person, &einheit, &Weise::Lesen) {
            None => Ok(roh),
            Some(_) => Err(Fehlercode::NichtGefunden),
        }
    }

    /// Drops every held list of roles, not only the ones of the room: a person who just got a role in the room has no entry
    /// that names it, and an entry that does not name the room would stay stale for 60 s.
    fn raum_vergessen(&self, _raum: &str) {
        let mut z = self.sperre();
        z.epoche = z.epoche.wrapping_add(1);
        z.rollen.clear();
    }
}

/// The key of the person from the sign-in name (section 3.1): lower case (ASCII only), the key form, and not a prefix of a
/// pseudonym (`ps_`), a customer pseudonym (`ft_`) or a unit pseudonym (`eh_`).
fn kennung_aus(name: &str) -> Option<String> {
    let k = name.to_ascii_lowercase();
    let vorsilbe = ["ps_", "ft_", "eh_"].iter().any(|v| k.starts_with(v));
    (schluessel_form(&k) && !vorsilbe).then_some(k)
}
