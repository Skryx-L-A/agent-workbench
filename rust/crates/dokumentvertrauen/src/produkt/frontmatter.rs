//! Front Matter nach dem eingeschränkten Format des Indexers.

use crate::k1::unicode_tabellen;
use crate::python::gleitkomma;
use crate::python::text::{ist_dezimal, ist_leerraum};
use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{paare, setze, sha, text, trim};

fn schluesselzeichen(c: char) -> bool {
    matches!(c, '_' | '-' | '.')
        || c.is_ascii_alphanumeric()
        || (!c.is_ascii()
            && (ist_dezimal(c)
                || unicode_tabellen::WORT.partition_point(|&g| g <= c as u32) % 2 != 0))
}

fn trennzeile(zeile: &str) -> bool {
    zeile.trim_end_matches([' ', '\t']) == "---"
}

fn scalar(text: &str) -> String {
    let s = trim(text);
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        return serde_json::from_str::<String>(s).unwrap_or_else(|_| {
            s[1..s.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\")
        });
    }
    let mut leer = None;
    for (i, z) in s.char_indices() {
        if ist_leerraum(z) {
            leer.get_or_insert(i);
        } else {
            if z == '#'
                && let Some(anfang) = leer
            {
                return s[..anfang].to_owned();
            }
            leer = None;
        }
    }
    s.to_owned()
}

/// Gibt erkannte Metadaten in Eingabereihenfolge und den verbleibenden Text zurück.
pub fn trenne(quelle: &str) -> (Option<Wert>, &str) {
    let s = quelle.strip_prefix('\u{feff}').unwrap_or(quelle);
    let Some((kopf, rest)) = s.split_once('\n') else {
        return (None, quelle);
    };
    if !trennzeile(kopf.strip_suffix('\r').unwrap_or(kopf)) {
        return (None, quelle);
    }
    let mut felder = Vec::new();
    let mut wert = String::new();
    let mut name = None;
    let mut verbraucht = 0;
    for zeile in rest.split_inclusive('\n') {
        verbraucht += zeile.len();
        let ohne_lf = zeile.strip_suffix('\n');
        let abschnitt = ohne_lf.unwrap_or(zeile);
        let ende = if ohne_lf.is_some() {
            abschnitt.trim_end_matches('\r')
        } else {
            abschnitt
        };
        if trennzeile(ende) && (ende.len() == abschnitt.len() || ende.len() + 1 == abschnitt.len())
        {
            if let Some(k) = name {
                setze(&mut felder, k, text(scalar(&wert)));
            }
            return (Some(Wert::Abbild(felder)), &rest[verbraucht..]);
        }
        let z = abschnitt.trim_end_matches(ist_leerraum);
        if z.is_empty() {
            continue;
        }
        if z.starts_with([' ', '\t']) {
            if name.is_none() {
                return (None, quelle);
            }
            wert.push(' ');
            wert.push_str(trim(z));
            continue;
        }
        let Some((k, v)) = z.split_once(':') else {
            return (None, quelle);
        };
        let mut zeichen = k.chars();
        if !zeichen
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            || !zeichen.all(schluesselzeichen)
            || (!v.is_empty() && !v.starts_with([' ', '\t']))
        {
            return (None, quelle);
        }
        if let Some(alt) = name.replace(text(k)) {
            setze(&mut felder, alt, text(scalar(&wert)));
        }
        wert = v.trim_start_matches([' ', '\t']).to_owned();
    }
    (None, quelle)
}

/// Hashes wie der Indexer, einschließlich Latin-1 als Rückfall.
pub fn hashes(roh: &[u8]) -> Wert {
    let latin;
    let quelle = match std::str::from_utf8(roh) {
        Ok(s) => s,
        Err(_) => {
            latin = roh.iter().copied().map(char::from).collect::<String>();
            &latin
        }
    };
    let (felder, inhalt) = trenne(quelle);
    let roh_hash = sha(roh);
    let inhalt_hash = if felder.is_some() {
        sha(inhalt.trim_start_matches(['\r', '\n']).as_bytes())
    } else {
        roh_hash.clone()
    };
    Wert::abbild([
        ("roh_sha256", text(roh_hash)),
        ("inhalt_sha256", text(inhalt_hash)),
        ("hat_front_matter", Wert::Bool(felder.is_some())),
    ])
}

fn yaml_aufloesung(s: &str) -> bool {
    if matches!(
        s,
        "~" | "<<"
            | "="
            | "null"
            | "Null"
            | "NULL"
            | ".nan"
            | ".NaN"
            | ".NAN"
            | "yes"
            | "Yes"
            | "YES"
            | "no"
            | "No"
            | "NO"
            | "true"
            | "True"
            | "TRUE"
            | "false"
            | "False"
            | "FALSE"
            | "on"
            | "On"
            | "ON"
            | "off"
            | "Off"
            | "OFF"
    ) {
        return true;
    }
    let n = s.strip_prefix(['-', '+']).unwrap_or(s);
    if matches!(n, ".inf" | ".Inf" | ".INF") {
        return true;
    }
    let ziffer = |b: u8| b.is_ascii_digit() || b == b'_';
    let beginnt = |s: &str| s.as_bytes().first().is_some_and(u8::is_ascii_digit);
    let sekunden = |s: &str| {
        (s.len() == 1 || s.len() == 2 && s.as_bytes()[0] <= b'5')
            && s.bytes().all(|b| b.is_ascii_digit())
    };
    let sexagesimal = |ganz: &str, dezimal: bool| {
        let Some((a, r)) = ganz.split_once(':') else {
            return false;
        };
        beginnt(a)
            && (dezimal || !a.starts_with('0'))
            && a.bytes().all(ziffer)
            && r.split(':').all(sekunden)
    };
    for (prefix, radix) in [("0b", 2), ("0x", 16)] {
        if let Some(r) = n.strip_prefix(prefix) {
            return !r.is_empty() && r.chars().all(|c| c == '_' || c.is_digit(radix));
        }
    }
    if n == "0"
        || beginnt(n)
            && n.bytes().all(ziffer)
            && (!n.starts_with('0') || n.bytes().all(|b| b <= b'7' || b == b'_'))
        || sexagesimal(n, false)
    {
        return true;
    }
    if let Some((ganz, rest)) = n.split_once('.') {
        if sexagesimal(ganz, true) && rest.bytes().all(ziffer) {
            return true;
        }
        let (bruch, exponent) = rest
            .split_once(['e', 'E'])
            .map_or((rest, None), |(b, e)| (b, Some(e)));
        if (beginnt(ganz) && ganz.bytes().all(ziffer)
            || ganz.is_empty() && s == n && beginnt(bruch))
            && bruch.bytes().all(ziffer)
            && exponent.is_none_or(|e| {
                e.strip_prefix(['-', '+'])
                    .is_some_and(|e| !e.is_empty() && e.bytes().all(|b| b.is_ascii_digit()))
            })
        {
            return true;
        }
    }
    yaml_datum(s)
}

fn yaml_datum(s: &str) -> bool {
    fn stellen(s: &str, min: usize, max: usize) -> bool {
        (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    }
    let Some((y, r)) = s.split_once('-') else {
        return false;
    };
    let Some((m, r)) = r.split_once('-') else {
        return false;
    };
    if !stellen(y, 4, 4) || !stellen(m, 1, 2) {
        return false;
    }
    let Some((d, uhr)) = r.split_once(['T', 't', ' ', '\t']) else {
        return m.len() == 2 && stellen(r, 2, 2);
    };
    let trennzeichen = r.as_bytes()[d.len()];
    let uhr = if matches!(trennzeichen, b' ' | b'\t') {
        uhr.trim_start_matches([' ', '\t'])
    } else {
        uhr
    };
    let Some((h, r)) = uhr.split_once(':') else {
        return false;
    };
    let Some((min, r)) = r.split_once(':') else {
        return false;
    };
    if !stellen(d, 1, 2) || !stellen(h, 1, 2) || !stellen(min, 2, 2) {
        return false;
    }
    let Some(sec) = r.get(..2) else { return false };
    if !stellen(sec, 2, 2) {
        return false;
    }
    let r = &r[2..];
    let r = r
        .strip_prefix('.')
        .map_or(r, |r| r.trim_start_matches(|c: char| c.is_ascii_digit()));
    if r.is_empty() {
        return true;
    }
    let zone = r.trim_start_matches([' ', '\t']);
    if zone == "Z" {
        return true;
    }
    let Some(z) = zone.strip_prefix(['-', '+']) else {
        return false;
    };
    z.split_once(':').map_or_else(
        || stellen(z, 1, 2),
        |(h, m)| stellen(h, 1, 2) && stellen(m, 2, 2),
    )
}

fn yaml_text(s: &str, einzug: usize) -> Ergebnis<String> {
    let ist_umbruch = |c| matches!(c, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let sonder = s.chars().any(|c| c != '\u{85}' &&
        matches!(c, '\u{0}'..='\u{9}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}' | '\u{10ffff}'));
    let block_unmoeglich = s
        .chars()
        .zip(s.chars().skip(1))
        .any(|(a, b)| a == ' ' && ist_umbruch(b) || ist_umbruch(a) && b == ' ');
    if sonder || block_unmoeglich {
        let mut aus = String::from("\"");
        for c in s.chars() {
            let escape = match c {
                '\0' => "\\0",
                '\u{7}' => "\\a",
                '\u{8}' => "\\b",
                '\t' => "\\t",
                '\n' => "\\n",
                '\u{b}' => "\\v",
                '\u{c}' => "\\f",
                '\r' => "\\r",
                '\u{1b}' => "\\e",
                '"' => "\\\"",
                '\\' => "\\\\",
                '\u{85}' => "\\N",
                '\u{2028}' => "\\L",
                '\u{2029}' => "\\P",
                '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => {
                    aus.push_str(&format!("\\x{:02X}", c as u32));
                    continue;
                }
                '\u{feff}' | '\u{fffe}' | '\u{ffff}' => {
                    aus.push_str(&format!("\\u{:04X}", c as u32));
                    continue;
                }
                c if c as u32 > 0xffff => {
                    aus.push_str(&format!("\\U{:08X}", c as u32));
                    continue;
                }
                _ => {
                    aus.push(c);
                    continue;
                }
            };
            aus.push_str(escape);
        }
        aus.push('"');
        return Ok(aus);
    }
    let quoted = s.is_empty()
        || s.starts_with(|c| "#,[]{}&*!|>'\"%@`".contains(c))
        || s.starts_with("---")
        || s.starts_with("...")
        || s.starts_with(' ')
        || s.ends_with([' ', ':'])
        || s.contains(": ")
        || s.contains(" #")
        || matches!(s, "-" | ":" | "?")
        || ["- ", ": ", "? "].iter().any(|p| s.starts_with(p))
        || yaml_aufloesung(s);
    if s.contains(ist_umbruch) || quoted {
        let mut aus = String::from("'");
        let mut folge = false;
        for c in s.chars() {
            if ist_umbruch(c) {
                if !folge && c == '\n' {
                    aus.push('\n');
                }
                folge = true;
            } else {
                if folge {
                    aus.push_str(&" ".repeat(einzug));
                }
                folge = false;
                if c == '\'' {
                    aus.push('\'');
                }
            }
            aus.push(c);
        }
        if folge {
            aus.push_str(&" ".repeat(einzug));
        }
        aus.push('\'');
        Ok(aus)
    } else {
        Ok(s.to_owned())
    }
}

fn scalar_yaml(wert: &Wert, einzug: usize) -> Ergebnis<Option<String>> {
    Ok(Some(match wert {
        Wert::Text(s) => yaml_text(s, einzug)?,
        Wert::Null => "null".into(),
        Wert::Bool(b) => b.to_string(),
        Wert::Int(i) => i.to_string(),
        Wert::Float(f) if f.is_nan() => ".nan".into(),
        Wert::Float(f) if f.is_infinite() => if f.is_sign_negative() {
            "-.inf"
        } else {
            ".inf"
        }
        .into(),
        Wert::Float(f) => {
            let mut s = gleitkomma::darstellung(*f);
            if let Some(i) = s.find('e')
                && !s[..i].contains('.')
            {
                s.insert_str(i, ".0");
            }
            s
        }
        Wert::Liste(v) if v.is_empty() => "[]".into(),
        Wert::Abbild(v) if v.is_empty() => "{}".into(),
        Wert::Liste(_) | Wert::Abbild(_) => return Ok(None),
        _ => return Err(Fehler::neu("YAML-Typ nicht unterstützt")),
    }))
}

fn yaml_block(wert: &Wert, einzug: usize, aus: &mut String) -> Ergebnis<()> {
    match wert {
        Wert::Abbild(p) => {
            for (i, (k, v)) in p.iter().enumerate() {
                if i > 0 {
                    aus.push_str(&" ".repeat(einzug));
                }
                if k.als_text()
                    .is_some_and(|s| s.contains(['\n', '\u{85}', '\u{2028}', '\u{2029}']))
                {
                    return Err(Fehler::neu("Mehrzeiliger YAML-Schlüssel"));
                }
                let key = scalar_yaml(k, einzug + 2)?
                    .filter(|s| !s.contains('\n') && s.chars().count() < 128)
                    .ok_or_else(|| Fehler::neu("Komplexer YAML-Schlüssel"))?;
                aus.push_str(&key);
                aus.push(':');
                if let Some(s) = scalar_yaml(v, einzug + 2)? {
                    aus.push(' ');
                    aus.push_str(&s);
                    aus.push('\n');
                } else {
                    aus.push('\n');
                    let tiefe = if matches!(v, Wert::Liste(_)) {
                        einzug
                    } else {
                        einzug + 2
                    };
                    aus.push_str(&" ".repeat(tiefe));
                    yaml_block(v, tiefe, aus)?;
                }
            }
        }
        Wert::Liste(l) => {
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    aus.push_str(&" ".repeat(einzug));
                }
                aus.push_str("- ");
                if let Some(s) = scalar_yaml(v, einzug + 2)? {
                    aus.push_str(&s);
                    aus.push('\n');
                } else {
                    yaml_block(v, einzug + 2, aus)?;
                }
            }
        }
        _ => return Err(Fehler::neu("YAML-Block erwartet")),
    }
    Ok(())
}

/// Schreibt die vom Produkt verwendete Teilmenge des PyYAML-Blockformats.
pub fn schreibe(inhalt: &str, felder: &Wert) -> Ergebnis<String> {
    paare(felder)?;
    let mut aus = String::from("---\n");
    if let Some(s) = scalar_yaml(felder, 2)? {
        aus.push_str(&s);
        aus.push('\n');
    } else {
        yaml_block(felder, 0, &mut aus)?;
    }
    aus.push_str("---\n\n");
    aus.push_str(inhalt);
    Ok(aus)
}
