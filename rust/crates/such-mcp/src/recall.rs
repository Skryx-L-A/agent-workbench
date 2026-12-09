//! The rules of the recall without input, output or clock (contract `rust/spec/brain-hooks`, section 4): the check of the input,
//! the question, the request line, the choice of the hits and the text for the model. [`crate::hook`] runs them with the socket
//! and the deadline.

use serde_json::{Map, Value};

/// The largest input on stdin, in bytes (section 4.2).
pub const MAX_EINGABE: usize = 1_048_576;

/// The longest question, in bytes (section 4.3, point 1).
pub const MAX_FRAGE: usize = 2000;

/// The number of hits asked for (section 4.3, point 2).
pub const K: u32 = 4;

/// The threshold on the cosine, in thousandths (0.44; section 4.3, point 3).
pub const SCHWELLE_TAUSENDSTEL: i64 = 440;

/// The largest distance to the best cosine, in thousandths (0.10).
pub const MARGE_TAUSENDSTEL: i64 = 100;

/// The longest text for the model, in bytes (section 4.4).
pub const MAX_TEXT: usize = 4000;

/// The codes of section 4.4 (the line on stderr is `such-mcp: <code>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// `brain.eingabe`: stdin is no valid object of the form of section 4.2.
    Eingabe,
    /// `brain.eingabe_gross`: stdin has more than [`MAX_EINGABE`] bytes.
    EingabeGross,
    /// `brain.socket`: the socket is missing, takes no connection, or the connection ends without an answer line.
    Socket,
    /// `brain.frist`: the deadline is over.
    Frist,
    /// `brain.antwort`: the answer is no object with a list `hits`, or it carries `error`.
    Antwort,
    /// `brain.aufruf`: a wrong call (exit code 64).
    Aufruf,
}

impl Code {
    /// The name of the code.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Code::Eingabe => "brain.eingabe",
            Code::EingabeGross => "brain.eingabe_gross",
            Code::Socket => "brain.socket",
            Code::Frist => "brain.frist",
            Code::Antwort => "brain.antwort",
            Code::Aufruf => "brain.aufruf",
        }
    }
}

/// The keys of the closed form of section 4.2.
const FELDER: [&str; 4] = ["ereignis", "fassung", "harness", "text"];

/// Checks the bytes of stdin against section 4.2 and returns the field `text`.
///
/// # Errors
///
/// [`Code::EingabeGross`] above [`MAX_EINGABE`] bytes; [`Code::Eingabe`] for every other fault, also a duplicate key.
pub fn eingabe(bytes: &[u8]) -> Result<String, Code> {
    if bytes.len() > MAX_EINGABE {
        return Err(Code::EingabeGross);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Code::Eingabe)?;
    let Ok(Value::Object(o)) = serde_json::from_str::<Value>(text) else {
        return Err(Code::Eingabe);
    };
    let form = o.len() == FELDER.len()
        && FELDER.iter().all(|f| o.contains_key(*f))
        && oberste_schluessel(text) == FELDER.len()
        && o["fassung"].as_u64() == Some(1)
        && matches!(o["harness"].as_str(), Some("pi" | "opencode"))
        && o["ereignis"].as_str() == Some("prompt");
    match (form, o.get("text")) {
        (true, Some(Value::String(t))) => Ok(t.clone()),
        _ => Err(Code::Eingabe),
    }
}

/// The number of keys of the outermost object of valid JSON text, counted in the text itself: a duplicate key counts twice,
/// while the parsed map holds it once.
fn oberste_schluessel(text: &str) -> usize {
    let mut tiefe = 0usize;
    let mut zahl = 0usize;
    let mut erwartet_schluessel = false;
    let mut in_text = false;
    let mut maskiert = false;
    for c in text.chars() {
        if in_text {
            if maskiert {
                maskiert = false;
            } else if c == '\\' {
                maskiert = true;
            } else if c == '"' {
                in_text = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_text = true;
                if tiefe == 1 && erwartet_schluessel {
                    zahl += 1;
                    erwartet_schluessel = false;
                }
            }
            // The flag only counts at depth 1: there a key follows `{` or `,`, and after a nested value only `,` or `}` follow.
            '{' | '[' => {
                tiefe += 1;
                erwartet_schluessel = true;
            }
            '}' | ']' => tiefe = tiefe.saturating_sub(1),
            ',' => erwartet_schluessel = true,
            _ => {}
        }
    }
    zahl
}

/// The question of section 4.3, point 1: the first [`MAX_FRAGE`] bytes of `text`, cut at the border of a character, without
/// white space at the edges. Empty means: no request.
#[must_use]
pub fn frage(text: &str) -> &str {
    // A search without a loop: 0 is always a border, so `find` never comes back empty.
    let ende = (0..=text.len().min(MAX_FRAGE))
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0);
    text[..ende].trim()
}

/// The request line without LF: `{"op":"search","query":<frage>,"k":4}`.
#[must_use]
pub fn anfrage(frage: &str) -> String {
    format!(
        "{{\"op\":\"search\",\"query\":{},\"k\":{K}}}",
        Value::from(frage)
    )
}

/// The text for the model from the answer line (section 4.3, points 3 and 4, and section 4.4); `None` when no hit counts.
///
/// # Errors
///
/// [`Code::Antwort`] when the answer is no object with a list `hits`, or carries `error`.
pub fn kontext(antwort: &str) -> Result<Option<String>, Code> {
    let Ok(Value::Object(o)) = serde_json::from_str::<Value>(antwort) else {
        return Err(Code::Antwort);
    };
    if o.contains_key("error") {
        return Err(Code::Antwort);
    }
    let Some(Value::Array(hits)) = o.get("hits") else {
        return Err(Code::Antwort);
    };
    let gezaehlt: Vec<(i64, &Map<String, Value>)> = hits
        .iter()
        .filter_map(|h| {
            let h = h.as_object()?;
            Some((tausendstel(h.get("cosine")?.as_f64()?), h))
        })
        .collect();
    let Some(bester) = gezaehlt.iter().map(|(c, _)| *c).max() else {
        return Ok(None);
    };
    let mut text = String::new();
    for (c, h) in gezaehlt {
        if c < SCHWELLE_TAUSENDSTEL || bester - c > MARGE_TAUSENDSTEL {
            continue;
        }
        let (Some(titel), Some(auszug)) = (
            h.get("title").and_then(Value::as_str),
            h.get("snippet").and_then(Value::as_str),
        ) else {
            continue;
        };
        let zeile = format!("- {}: {}", sauber(titel), sauber(auszug));
        let neu = if text.is_empty() {
            zeile.len()
        } else {
            text.len() + 1 + zeile.len()
        };
        if neu > MAX_TEXT {
            break;
        }
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&zeile);
    }
    Ok(Some(text).filter(|t| !t.is_empty()))
}

/// A cosine in thousandths, rounded (so that the bounds 0.44 and 0.10 are exact).
#[allow(clippy::cast_possible_truncation)]
fn tausendstel(c: f64) -> i64 {
    (c * 1000.0).round() as i64
}

/// A text without control characters; a line break becomes a space.
fn sauber(t: &str) -> String {
    t.chars()
        .filter_map(|c| match c {
            '\n' | '\r' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

/// The line on stdout (section 4.4) with LF.
#[must_use]
pub fn zeile(kontext: Option<&str>) -> String {
    format!(
        "{{\"kontext\":{}}}\n",
        kontext.map_or(Value::Null, Value::from)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gueltig(text: &str) -> String {
        format!(
            "{{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":{}}}",
            Value::from(text)
        )
    }

    #[test]
    fn eingabe_form() {
        assert_eq!(eingabe(gueltig("frage").as_bytes()), Ok("frage".to_owned()));
        let oc = "{\"fassung\":1,\"harness\":\"opencode\",\"ereignis\":\"prompt\",\"text\":\"x\"}";
        assert_eq!(eingabe(oc.as_bytes()), Ok("x".to_owned()));
        for falsch in [
            "",
            "[]",
            "{}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\"}",
            "{\"fassung\":2,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"x\"}",
            "{\"fassung\":1.0,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"x\"}",
            "{\"fassung\":1,\"harness\":\"copilot\",\"ereignis\":\"prompt\",\"text\":\"x\"}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"start\",\"text\":\"x\"}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":1}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"x\",\"cwd\":\"/a\"}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"x\",\"text\":\"y\"}",
            "{\"fassung\":1,\"harness\":\"pi\",\"ereignis\":\"prompt\",\"text\":\"x\"} x",
        ] {
            assert_eq!(eingabe(falsch.as_bytes()), Err(Code::Eingabe), "{falsch}");
        }
        assert_eq!(eingabe(&[0xff]), Err(Code::Eingabe));
        let gross = vec![b' '; MAX_EINGABE + 1];
        assert_eq!(eingabe(&gross), Err(Code::EingabeGross));
        let mut genau = gueltig("x").into_bytes();
        genau.resize(MAX_EINGABE, b' ');
        assert_eq!(eingabe(&genau), Ok("x".to_owned()));
    }

    #[test]
    fn schluessel_im_text() {
        assert_eq!(oberste_schluessel("{}"), 0);
        assert_eq!(oberste_schluessel("{\"a\":1}"), 1);
        assert_eq!(oberste_schluessel("{\"a\":1,\"a\":2}"), 2);
        assert_eq!(
            oberste_schluessel("{\"a\":{\"b\":1,\"c\":2},\"d\":[1,{\"e\":3}]}"),
            2
        );
        assert_eq!(oberste_schluessel("{\"a\":\"x,\\\"y\\\\\",\"b\":\"{\"}"), 2);
        assert_eq!(oberste_schluessel("{\"a\":[1,2],\"b\":3}"), 2);
        assert_eq!(oberste_schluessel("{\"a\":[],\"b\":[]} ]]"), 2);
    }

    #[test]
    fn frage_kuerzen() {
        assert_eq!(frage("  a b  "), "a b");
        assert_eq!(frage(""), "");
        let lang = "a".repeat(MAX_FRAGE + 5);
        assert_eq!(frage(&lang).len(), MAX_FRAGE);
        let mehr = format!("{}\u{00e4}z", "a".repeat(MAX_FRAGE - 1));
        assert_eq!(frage(&mehr), "a".repeat(MAX_FRAGE - 1));
        let genau = format!("{}\u{00e4}", "a".repeat(MAX_FRAGE - 2));
        assert_eq!(frage(&genau), genau);
        // a character of four bytes across the border: the cut goes back to the start of the character, one byte or three
        let vier = format!("{}\u{1f600}z", "a".repeat(MAX_FRAGE - 1));
        assert_eq!(frage(&vier), "a".repeat(MAX_FRAGE - 1));
        let vier_drei = format!("{}\u{1f600}z", "a".repeat(MAX_FRAGE - 3));
        assert_eq!(frage(&vier_drei), "a".repeat(MAX_FRAGE - 3));
        assert_eq!(
            anfrage("a\"b"),
            "{\"op\":\"search\",\"query\":\"a\\\"b\",\"k\":4}"
        );
    }

    fn treffer(cos: &[f64]) -> String {
        let h: Vec<String> = cos
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{{\"title\":\"t{i}\",\"snippet\":\"s{i}\",\"cosine\":{c}}}"))
            .collect();
        format!(
            "{{\"fallback\":false,\"hits\":[{}],\"gesperrt\":3}}",
            h.join(",")
        )
    }

    #[test]
    fn auswahl() {
        assert_eq!(
            kontext(&treffer(&[0.6, 0.5, 0.499, 0.44])),
            Ok(Some("- t0: s0\n- t1: s1".to_owned()))
        );
        assert_eq!(
            kontext(&treffer(&[0.44, 0.4394])),
            Ok(Some("- t0: s0".to_owned()))
        );
        assert_eq!(kontext(&treffer(&[0.43])), Ok(None));
        assert_eq!(kontext(&treffer(&[])), Ok(None));
        assert_eq!(
            kontext(
                "{\"hits\":[{\"title\":\"a\",\"snippet\":\"b\"},{\"title\":\"c\",\"snippet\":\"d\",\"cosine\":0.5}]}"
            ),
            Ok(Some("- c: d".to_owned()))
        );
        assert_eq!(
            kontext(
                "{\"hits\":[{\"snippet\":\"b\",\"cosine\":0.9},{\"title\":\"c\",\"snippet\":\"d\",\"cosine\":0.85}]}"
            ),
            Ok(Some("- c: d".to_owned()))
        );
        assert_eq!(kontext("{\"hits\":[1,\"x\"]}"), Ok(None));
        for falsch in [
            "",
            "[]",
            "{}",
            "{\"hits\":{}}",
            "{\"error\":\"x\",\"hits\":[]}",
            "null",
        ] {
            assert_eq!(kontext(falsch), Err(Code::Antwort), "{falsch}");
        }
    }

    #[test]
    fn text_grenze_und_steuerzeichen() {
        assert_eq!(sauber("a\nb\r\tc\u{7}d"), "a b cd");
        let auszug = "x".repeat(1990);
        let h = format!(
            "{{\"hits\":[{0},{0},{0}]}}",
            format!("{{\"title\":\"t\",\"snippet\":\"{auszug}\",\"cosine\":0.5}}")
        );
        let t = kontext(&h).expect("answer").expect("text");
        assert_eq!(t.len(), 2 * (1995) + 1);
        let genau = "y".repeat(MAX_TEXT - 5);
        let h =
            format!("{{\"hits\":[{{\"title\":\"t\",\"snippet\":\"{genau}\",\"cosine\":0.5}}]}}");
        assert_eq!(
            kontext(&h).expect("answer").map(|t| t.len()),
            Some(MAX_TEXT)
        );
        let zu = "y".repeat(MAX_TEXT - 4);
        let h = format!("{{\"hits\":[{{\"title\":\"t\",\"snippet\":\"{zu}\",\"cosine\":0.5}}]}}");
        assert_eq!(kontext(&h), Ok(None));
    }

    #[test]
    fn codes_und_zeile() {
        let namen: Vec<&str> = [
            Code::Eingabe,
            Code::EingabeGross,
            Code::Socket,
            Code::Frist,
            Code::Antwort,
            Code::Aufruf,
        ]
        .iter()
        .map(|c| c.name())
        .collect();
        assert_eq!(
            namen,
            [
                "brain.eingabe",
                "brain.eingabe_gross",
                "brain.socket",
                "brain.frist",
                "brain.antwort",
                "brain.aufruf"
            ]
        );
        assert_eq!(zeile(None), "{\"kontext\":null}\n");
        assert_eq!(zeile(Some("a\"b")), "{\"kontext\":\"a\\\"b\"}\n");
    }
}
