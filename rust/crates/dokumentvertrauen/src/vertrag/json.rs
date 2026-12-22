//! Kanonisches JSON wie Python `json.dumps` (`sort_keys`, kein `ensure_ascii`, kompakte Trenner).

use std::fmt::Write;

use super::wert::Wert;
use super::{Ergebnis, Fehler};
use crate::python::gleitkomma;

/// Schreibt einen JSON-Text mit den Escapes von Python (`ensure_ascii=False`).
pub fn schreibe_text(ziel: &mut impl Write, text: &str) -> std::fmt::Result {
    ziel.write_char('"')?;
    let mut rest = text;
    while let Some(pos) = rest.find(|c: char| c < ' ' || c == '"' || c == '\\') {
        ziel.write_str(&rest[..pos])?;
        let zeichen = rest[pos..].chars().next().unwrap_or_default();
        match zeichen {
            '"' => ziel.write_str("\\\"")?,
            '\\' => ziel.write_str("\\\\")?,
            '\n' => ziel.write_str("\\n")?,
            '\r' => ziel.write_str("\\r")?,
            '\t' => ziel.write_str("\\t")?,
            '\u{8}' => ziel.write_str("\\b")?,
            '\u{c}' => ziel.write_str("\\f")?,
            andere => write!(ziel, "\\u{:04x}", andere as u32)?,
        }
        rest = &rest[pos + zeichen.len_utf8()..];
    }
    ziel.write_str(rest)?;
    ziel.write_char('"')
}

/// Schreibt einen Float wie Python (`repr`, `NaN`, `Infinity`).
pub fn schreibe_float(ziel: &mut impl Write, x: f64) -> std::fmt::Result {
    if x.is_nan() {
        ziel.write_str("NaN")
    } else if x.is_infinite() {
        ziel.write_str(if x > 0.0 { "Infinity" } else { "-Infinity" })
    } else {
        ziel.write_str(&gleitkomma::darstellung(x))
    }
}

/// Maskiert alles außerhalb von ASCII wie `ensure_ascii=True`.
pub fn ascii_maskieren(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for zeichen in text.chars() {
        if zeichen.is_ascii() {
            aus.push(zeichen);
        } else {
            let mut einheiten = [0u16; 2];
            for einheit in zeichen.encode_utf16(&mut einheiten) {
                let _ = write!(aus, "\\u{einheit:04x}");
            }
        }
    }
    aus
}

fn schluessel(wert: &Wert) -> Ergebnis<&str> {
    wert.als_text()
        .ok_or_else(|| Fehler::neu("JSON-Objekte brauchen Text-Schlüssel"))
}

/// Schreibt einen Wert kanonisch (Schlüssel sortiert, kompakt); Bytes und Mengen sind kein JSON.
pub fn schreibe_kanonisch(ziel: &mut impl Write, wert: &Wert) -> Ergebnis<()> {
    let fehler = |_| Fehler::neu("Schreiben fehlgeschlagen");
    match wert {
        Wert::Null => ziel.write_str("null").map_err(fehler),
        Wert::Bool(b) => ziel
            .write_str(if *b { "true" } else { "false" })
            .map_err(fehler),
        Wert::Int(i) => write!(ziel, "{i}").map_err(fehler),
        Wert::Float(x) => schreibe_float(ziel, *x).map_err(fehler),
        Wert::Text(t) => schreibe_text(ziel, t).map_err(fehler),
        Wert::Liste(l) | Wert::Tupel(l) => {
            ziel.write_char('[').map_err(fehler)?;
            for (i, element) in l.iter().enumerate() {
                if i > 0 {
                    ziel.write_char(',').map_err(fehler)?;
                }
                schreibe_kanonisch(ziel, element)?;
            }
            ziel.write_char(']').map_err(fehler)
        }
        Wert::Abbild(paare) => {
            let mut sortiert = paare
                .iter()
                .map(|(k, v)| Ok((schluessel(k)?, v)))
                .collect::<Ergebnis<Vec<_>>>()?;
            sortiert.sort_by(|a, b| a.0.cmp(b.0));
            ziel.write_char('{').map_err(fehler)?;
            for (i, (k, v)) in sortiert.into_iter().enumerate() {
                if i > 0 {
                    ziel.write_char(',').map_err(fehler)?;
                }
                schreibe_text(ziel, k).map_err(fehler)?;
                ziel.write_char(':').map_err(fehler)?;
                schreibe_kanonisch(ziel, v)?;
            }
            ziel.write_char('}').map_err(fehler)
        }
        Wert::Bytes(_) | Wert::Menge(_) => {
            Err(Fehler::neu("Bytes und Mengen haben keine JSON-Form"))
        }
    }
}

pub fn kanonisch(wert: &Wert) -> Ergebnis<String> {
    let mut aus = String::new();
    schreibe_kanonisch(&mut aus, wert)?;
    Ok(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanonisch_sortiert_und_maskiert_wie_python() {
        let wert = Wert::abbild([
            ("b", Wert::Float(1e-5)),
            (
                "a",
                Wert::Liste(vec![Wert::Int(2), Wert::Null, Wert::Bool(true)]),
            ),
            ("ä", Wert::Text("\"x\\\n\u{1f}é😀".to_owned())),
        ]);
        assert_eq!(
            kanonisch(&wert).unwrap(),
            "{\"a\":[2,null,true],\"b\":1e-05,\"ä\":\"\\\"x\\\\\\n\\u001fé😀\"}"
        );
    }

    #[test]
    fn ascii_maskierung_nutzt_surrogatpaare() {
        assert_eq!(ascii_maskieren("é😀"), "\\u00e9\\ud83d\\ude00");
    }
}
