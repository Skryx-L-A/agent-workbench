//! Liest und ersetzt Sidecar-Dateien mit geordneten JSON-Objekten.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::vertrag::wert::Wert;
use crate::vertrag::{Ergebnis, Fehler};

use super::{daten, setze};

fn ungueltig() -> Fehler {
    Fehler::neu("Ungültiges Sidecar-JSON")
}

fn leer(s: &mut &str) {
    *s = s.trim_start_matches([' ', '\t', '\r', '\n']);
}

fn esse(s: &mut &str, zeichen: char) -> bool {
    leer(s);
    if let Some(r) = s.strip_prefix(zeichen) {
        *s = r;
        true
    } else {
        false
    }
}

fn string(s: &mut &str) -> Ergebnis<Wert> {
    leer(s);
    if !s.starts_with('"') {
        return Err(ungueltig());
    }
    let mut maskiert = false;
    for (i, b) in s.bytes().enumerate().skip(1) {
        if maskiert {
            maskiert = false;
        } else if b == b'\\' {
            maskiert = true;
        } else if b == b'"' {
            let v = serde_json::from_str(&s[..=i]).map_err(|_| ungueltig())?;
            *s = &s[i + 1..];
            return Ok(Wert::Text(v));
        }
    }
    Err(ungueltig())
}

fn wert(s: &mut &str, tiefe: usize) -> Ergebnis<Wert> {
    if tiefe >= 128 {
        return Err(Fehler::neu("Sidecar zu tief verschachtelt"));
    }
    if esse(s, '{') {
        let mut p = Vec::new();
        if !esse(s, '}') {
            loop {
                let key = string(s)?;
                if !esse(s, ':') {
                    return Err(ungueltig());
                }
                setze(&mut p, key, wert(s, tiefe + 1)?);
                if esse(s, '}') {
                    break;
                }
                if !esse(s, ',') {
                    return Err(ungueltig());
                }
            }
        }
        return Ok(Wert::Abbild(p));
    }
    if esse(s, '[') {
        let mut l = Vec::new();
        if !esse(s, ']') {
            loop {
                l.push(wert(s, tiefe + 1)?);
                if esse(s, ']') {
                    break;
                }
                if !esse(s, ',') {
                    return Err(ungueltig());
                }
            }
        }
        return Ok(Wert::Liste(l));
    }
    if s.starts_with('"') {
        return string(s);
    }
    let ende = s
        .find([' ', '\t', '\r', '\n', ',', ']', '}'])
        .unwrap_or(s.len());
    let (skalar, rest) = s.split_at(ende);
    *s = rest;
    let v = match skalar {
        "NaN" => Wert::Float(f64::NAN),
        "Infinity" => Wert::Float(f64::INFINITY),
        "-Infinity" => Wert::Float(f64::NEG_INFINITY),
        "true" => Wert::Bool(true),
        "false" => Wert::Bool(false),
        "null" => Wert::Null,
        _ => {
            if skalar.contains(['.', 'e', 'E']) {
                let _ =
                    serde_json::from_str::<serde_json::Number>(skalar).map_err(|_| ungueltig())?;
                Wert::Float(skalar.parse().map_err(|_| ungueltig())?)
            } else {
                let ohne_vorzeichen = skalar.strip_prefix('-').unwrap_or(skalar);
                if !ohne_vorzeichen.bytes().all(|n| n.is_ascii_digit())
                    || ohne_vorzeichen.len() > 1 && ohne_vorzeichen.starts_with('0')
                {
                    return Err(ungueltig());
                }
                Wert::Int(skalar.parse().map_err(|_| ungueltig())?)
            }
        }
    };
    Ok(v)
}

/// Dekodiert das JSON eines Sidecars; die letzte Angabe eines Schlüssels gewinnt.
pub fn dekodiere(mut json: &str) -> Ergebnis<Wert> {
    let v = wert(&mut json, 0)?;
    leer(&mut json);
    if !json.is_empty() {
        return Err(ungueltig());
    }
    Ok(v)
}

/// Ergänzt die Endung `.json` wie die Python-Referenz.
pub fn pfad(md_pfad: &Path) -> PathBuf {
    let mut ziel = md_pfad.as_os_str().to_owned();
    ziel.push(".json");
    ziel.into()
}

/// Liest einen UTF-8-Sidecar.
pub fn lese(datei: &Path) -> Ergebnis<Wert> {
    let json = fs::read_to_string(datei).map_err(|f| Fehler::neu(f.to_string()))?;
    dekodiere(&json)
}

/// Ersetzt einen Sidecar atomar durch eine Datei im gleichen Verzeichnis.
pub fn schreibe(datei: &Path, wert: &Wert) -> Ergebnis<()> {
    ersetze_text(datei, &daten::json_zeile(wert, true)?)
}

/// Ersetzt eine Datei atomar durch den Text: erst eine neue Datei im gleichen Verzeichnis, dann `rename`.
pub(super) fn ersetze_text(datei: &Path, json: &str) -> Ergebnis<()> {
    static FOLGE: AtomicU64 = AtomicU64::new(0);
    let mut temp;
    let (pfad, mut offen) = loop {
        temp = datei.as_os_str().to_owned();
        temp.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            FOLGE.fetch_add(1, Ordering::Relaxed)
        ));
        let pfad = PathBuf::from(temp);
        match OpenOptions::new().write(true).create_new(true).open(&pfad) {
            Ok(f) => break (pfad, f),
            Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(f) => return Err(Fehler::neu(f.to_string())),
        }
    };
    let geschrieben = offen.write_all(json.as_bytes());
    drop(offen);
    match geschrieben.and_then(|()| fs::rename(&pfad, datei)) {
        Ok(()) => Ok(()),
        Err(f) => {
            let _ = fs::remove_file(pfad);
            Err(Fehler::neu(f.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_ersetzt_datei_ohne_temporaere_reste() {
        let wurzel = std::env::temp_dir();
        let dir = (0..)
            .find_map(|n| {
                let dir = wurzel.join(format!("dv-sidecar-{}-{n}", std::process::id()));
                match fs::create_dir(&dir) {
                    Ok(()) => Some(dir),
                    Err(f) if f.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(f) => panic!("{f}"),
                }
            })
            .unwrap();
        let datei = pfad(&dir.join("datei.md"));
        fs::write(&datei, "{}").unwrap();
        let daten = dekodiere(r#"{"z":1,"a":["Ä",3],"z":-0.0}"#).unwrap();
        schreibe(&datei, &daten).unwrap();
        let geladen = lese(&datei).unwrap();
        let anzahl = fs::read_dir(&dir).unwrap().count();
        fs::remove_file(datei).unwrap();
        fs::remove_dir(dir).unwrap();
        assert_eq!(geladen.zu_json(), daten.zu_json());
        assert_eq!(anzahl, 1);
    }

    #[test]
    fn sidecar_lehnt_unvollstaendiges_und_nachgestelltes_json_ab() {
        for s in ["null false", "[1", "{\"a\":1,}", "01", "+1", "1.", "\"abc"] {
            assert!(dekodiere(s).is_err(), "{s}");
        }
    }
}
