//! The forms of keys, paths, places and times as the contract writes them. Each form is a small function; no crate for
//! regular expressions is needed. All of them are strict: a trailing line feed is no part of any form.

use notiz_kern::text::is_space;

/// The key form of contract 3: `^[a-z0-9][a-z0-9._-]{0,63}$`.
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

/// The form of an identifier of an area: 1 to 200 characters, no control character, no white space at either end.
#[must_use]
pub fn kennung_form(k: &str) -> bool {
    let zeichen: Vec<char> = k.chars().collect();
    let (Some(&erstes), Some(&letztes)) = (zeichen.first(), zeichen.last()) else {
        return false;
    };
    zeichen.len() <= 200
        && !is_space(erstes)
        && !is_space(letztes)
        && zeichen.iter().all(|c| !c.is_control())
}

/// The form of a branch name: no `..`, no `//`, no `/` and no `.lock` at the end.
#[must_use]
pub fn zweig_form(z: &str) -> bool {
    let b = z.as_bytes();
    let Some((erstes, rest)) = b.split_first() else {
        return false;
    };
    b.len() <= 200
        && (erstes.is_ascii_alphanumeric() || *erstes == b'_')
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'/' | b'-'))
        && !z.contains("..")
        && !z.contains("//")
        && !z.ends_with('/')
        && z.strip_suffix(".lock").is_none()
}

/// A character that stands literally in the path of a URL (`pchar` of RFC 3986 without the percent encoding).
fn pfadzeichen(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@".contains(&b)
}

/// The value of an upper case hex digit.
fn hexziffer(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// One part of the path of a URL, decoded. `None` when it is not written in its one form: a character that may stand literally
/// is never encoded, every other one always is, with upper case hex digits; the decoded part is a name after [`pfad_form`].
fn url_teil(teil: &str) -> Option<String> {
    let mut aus = Vec::with_capacity(teil.len());
    let mut bytes = teil.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let wert = hexziffer(bytes.next()?)? * 16 + hexziffer(bytes.next()?)?;
            if pfadzeichen(wert) || wert == b'/' {
                return None;
            }
            aus.push(wert);
        } else if pfadzeichen(b) {
            aus.push(b);
        } else {
            return None;
        }
    }
    String::from_utf8(aus).ok().filter(|t| pfad_form(t))
}

/// The two parts of a URL in its canonical form: `https://host[:port]` with the host in lower case and without `:443`, and the
/// decoded path without `/` at either end (`""` without a path). `None` for any other spelling. Nothing is computed away: a port
/// with a leading zero, port 0 or above 65535, an empty part, `.` or `..`, a needless percent encoding and a dot at the end of the
/// host are refused, because the limits of the admins compare locations by their spelling (section 4.5).
#[must_use]
pub fn url_teile(t: &str) -> Option<(String, String)> {
    let rest = t.strip_prefix("https://")?;
    let (autoritaet, pfad) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match autoritaet.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (autoritaet, None),
    };
    let host_gut = host
        .split('.')
        .all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    let port_gut = port.is_none_or(|p| {
        !p.starts_with('0')
            && p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u16>().is_ok_and(|n| n > 0)
    });
    if !host_gut || !port_gut || pfad.starts_with('/') {
        return None;
    }
    let mut kopf = format!("https://{}", host.to_ascii_lowercase());
    if let Some(p) = port.filter(|p| *p != "443") {
        kopf.push(':');
        kopf.push_str(p);
    }
    let pfad = pfad.strip_suffix('/').unwrap_or(pfad);
    if pfad.is_empty() {
        return Some((kopf, String::new()));
    }
    let teile: Vec<String> = pfad.split('/').map(url_teil).collect::<Option<_>>()?;
    Some((kopf, teile.join("/")))
}

/// The form of a URL of a location (section 4.2): canonical, see [`url_teile`].
#[must_use]
pub fn url_form(t: &str) -> bool {
    url_teile(t).is_some()
}

/// The form of the address of a page of a public portal in a place of discovery: `https://host[:port][/path]`, without query and
/// anchor. It is shown and never compared, so its spelling is free.
#[must_use]
pub fn adresse_form(t: &str) -> bool {
    let Some(rest) = t.strip_prefix("https://") else {
        return false;
    };
    let host_ende = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    if host_ende == 0 {
        return false;
    }
    let mut rest = &rest[host_ende..];
    if let Some(r) = rest.strip_prefix(':') {
        let ziffern = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        if ziffern == 0 || ziffern > 5 {
            return false;
        }
        rest = &r[ziffern..];
    }
    if rest.is_empty() {
        return true;
    }
    rest.strip_prefix('/').is_some_and(|pfad| {
        pfad.chars()
            .all(|c| !is_space(c) && !c.is_control() && c != '?' && c != '#')
    })
}

/// The form of a relative path: no empty part, no `.`, no `..`, no `\`, no control character, no `/` at either end.
#[must_use]
pub fn pfad_form(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.ends_with('/')
        && !p.contains('\\')
        && !p.chars().any(char::is_control)
        && p.split('/').all(|t| !matches!(t, "" | "." | ".."))
}

/// The form of an absolute path: `/`, or `/` and a path of the form [`pfad_form`] (trailing `/` allowed).
#[must_use]
pub fn absolut_form(t: &str) -> bool {
    let Some(rest) = t.strip_prefix('/') else {
        return false;
    };
    if t == "/" {
        return true;
    }
    let rest = rest.trim_end_matches('/');
    pfad_form(if rest.is_empty() { "x" } else { rest })
}

/// Whether a folder name is never entered: `90-secrets`, `_meta`, `.git`, `.obsidian` and every name with a leading dot,
/// after the folding of `notiz-kern`.
#[must_use]
pub fn teil_gesperrt(teil: &str) -> bool {
    notiz_kern::is_excluded(&[teil, "x.md"], false)
}

/// Whether a path lies in a locked folder or is a locked file: one of its parts is locked.
#[must_use]
pub fn pfad_gesperrt(p: &str) -> bool {
    p.split('/').any(teil_gesperrt)
}

/// The folder of a path: the part before the last `/`, the root `""` otherwise.
#[must_use]
pub fn ordner_von(rel: &str) -> &str {
    uebergang::rechnung::ordner_von(rel)
}

/// Whether `oben` covers `unten` by whole parts; `""` covers everything.
#[must_use]
pub fn deckt(oben: &str, unten: &str) -> bool {
    oben.is_empty() || unten == oben || unten.strip_prefix(oben).is_some_and(|r| r.starts_with('/'))
}

/// Whether a text with `://` has a name or password before `@` in its authority.
#[must_use]
pub fn hat_zugangsdaten(text: &str) -> bool {
    text.split_once("://")
        .is_some_and(|(_, rest)| rest.split('/').next().is_some_and(|a| a.contains('@')))
}

/// The identity of a place for `doppelt` and `ueberlappend`: scheme and host in lower case, no standard port `:443`, no `/` and
/// no `.git` at the end.
#[must_use]
pub fn ort_norm(text: &str) -> String {
    let mut text = text.to_owned();
    if let Some(rest) = text.strip_prefix("https://") {
        let (host, pfad) = rest
            .split_once('/')
            .map_or((rest, None), |(h, p)| (h, Some(p)));
        let host = host.to_lowercase();
        let host = host.strip_suffix(":443").unwrap_or(&host);
        text = format!(
            "https://{host}{}",
            pfad.map_or_else(String::new, |p| format!("/{p}"))
        );
    }
    let mut text = text.trim_end_matches('/');
    if let Some(ohne) = text.strip_suffix(".git") {
        text = ohne.trim_end_matches('/');
    }
    if text.is_empty() {
        "/".to_owned()
    } else {
        text.to_owned()
    }
}

/// A full commit: 40 or 64 lower case hex characters.
#[must_use]
pub fn commit_form(t: &str) -> bool {
    matches!(t.len(), 40 | 64) && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A sha256 in lower case hex.
#[must_use]
pub fn sha_form(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Takes `n` digits at `*i`.
fn ziffern(b: &[u8], i: &mut usize, n: usize) -> bool {
    let ende = *i + n;
    if b.len() >= ende && b[*i..ende].iter().all(u8::is_ascii_digit) {
        *i = ende;
        true
    } else {
        false
    }
}

/// Takes the byte `c` at `*i`.
fn zeichen(b: &[u8], i: &mut usize, c: u8) -> bool {
    if b.get(*i) == Some(&c) {
        *i += 1;
        true
    } else {
        false
    }
}

/// A point in time: ISO 8601 with date, time and zone (`Z` or `+hh:mm`).
#[must_use]
pub fn zeit_form(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    let mut gut = ziffern(b, &mut i, 4)
        && zeichen(b, &mut i, b'-')
        && ziffern(b, &mut i, 2)
        && zeichen(b, &mut i, b'-')
        && ziffern(b, &mut i, 2)
        && zeichen(b, &mut i, b'T')
        && ziffern(b, &mut i, 2)
        && zeichen(b, &mut i, b':')
        && ziffern(b, &mut i, 2);
    if !gut {
        return false;
    }
    if b.get(i) == Some(&b':') {
        i += 1;
        gut = ziffern(b, &mut i, 2);
        if gut && b.get(i) == Some(&b'.') {
            i += 1;
            let start = i;
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            gut = i > start;
        }
    }
    if !gut {
        return false;
    }
    if b.get(i) == Some(&b'Z') {
        return i + 1 == b.len();
    }
    matches!(b.get(i), Some(b'+' | b'-')) && {
        i += 1;
        ziffern(b, &mut i, 2) && zeichen(b, &mut i, b':') && ziffern(b, &mut i, 2) && i == b.len()
    }
}

/// The separator of the parts of a heading path.
const PFAD_TRENNER: &str = " > ";

/// Strips at most three spaces of indentation, the longest first.
fn ohne_einrueckung(z: &str) -> &str {
    z.strip_prefix("   ")
        .or_else(|| z.strip_prefix("  "))
        .or_else(|| z.strip_prefix(' '))
        .unwrap_or(z)
}

/// The level and the cleaned text of a heading in the style with `#` (ATX) in one line; `None` for any other line. Setext
/// headings (underlined with `===` or `---`) do not count.
fn ueberschrift(zeile: &str) -> Option<(usize, String)> {
    let z = ohne_einrueckung(zeile.trim_end_matches(['\n', '\r']));
    let stufe = z.chars().take_while(|c| *c == '#').count();
    let rest = z.get(stufe..)?;
    if !(1..=6).contains(&stufe) || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let rest = rest.trim_matches([' ', '\t']);
    // A closing run of `#` counts only after a space (or when it stands alone).
    let ohne = rest.trim_end_matches('#');
    let text = if ohne.is_empty() || ohne.ends_with([' ', '\t']) {
        ohne
    } else {
        rest
    };
    let worte: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    Some((stufe, worte.join(" ")))
}

/// The character, the length and the rest of a line that opens or closes a fenced code block (at least three `` ` `` or `~`).
fn zaun(zeile: &str) -> Option<(char, usize, &str)> {
    let z = ohne_einrueckung(zeile.trim_end_matches(['\n', '\r']));
    let zeichen = z.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let laenge = z.chars().take_while(|c| *c == zeichen).count();
    (laenge >= 3).then(|| (zeichen, laenge, &z[laenge..]))
}

/// The sections of a text: per heading outside of code blocks the character offset of its line and the heading path that holds
/// from there; the first entry is the text before the first heading, without a path.
fn abschnitte(text: &str) -> Vec<(usize, Option<String>)> {
    let mut aus = vec![(0, None)];
    let mut stapel: Vec<(usize, String)> = Vec::new();
    let mut offen: Option<(char, usize)> = None;
    let mut versatz = 0;
    for zeile in text.split_inclusive('\n') {
        let anfang = versatz;
        versatz += zeile.chars().count();
        if let Some((zeichen, laenge)) = offen {
            if zaun(zeile)
                .is_some_and(|(z, l, rest)| z == zeichen && l >= laenge && rest.trim().is_empty())
            {
                offen = None;
            }
            continue;
        }
        if let Some((zeichen, laenge, rest)) = zaun(zeile)
            && (zeichen == '~' || !rest.contains('`'))
        {
            offen = Some((zeichen, laenge));
            continue;
        }
        let Some((stufe, text)) = ueberschrift(zeile) else {
            continue;
        };
        stapel.retain(|(s, _)| *s < stufe);
        if !text.is_empty() {
            stapel.push((stufe, text));
        }
        let pfad = stapel
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join(PFAD_TRENNER);
        aus.push((
            anfang,
            (!pfad.is_empty() && kennung_form(&pfad)).then_some(pfad),
        ));
    }
    aus
}

/// The area of a unit of a rating: the heading path of the section in which the unit begins (section 7.2). `versatz` is a
/// character offset (a Unicode scalar value is one character) in `text`, the text after the front matter of the document.
///
/// The headings are those of the style with `#`, six levels, with at most three spaces of indentation, outside of code blocks
/// fenced with `` ` `` or `~`. The parts are joined with ` > `. A heading without text starts no part. Text before the first
/// heading has no area. A path over 200 characters, or one outside the form of an identifier ([`kennung_form`]), is never cut: the
/// unit has no area then. An offset at or behind the end of the text has none either.
#[must_use]
pub fn ueberschriftenpfad(text: &str, versatz: usize) -> Option<String> {
    if versatz >= text.chars().count() {
        return None;
    }
    let abschnitte = abschnitte(text);
    let nr = abschnitte.partition_point(|(a, _)| *a <= versatz);
    nr.checked_sub(1).and_then(|i| abschnitte[i].1.clone())
}
