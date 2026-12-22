//! Prüft Sidecars in der Feldreihenfolge der Python-Referenz.

use crate::vertrag::wert::Wert;

use super::{daten, liste, text, trim};

const HERKUNFT: &[&str] = &[
    "system",
    "quelle_id",
    "url",
    "titel",
    "autor",
    "erstellt_am",
    "geaendert_am",
    "revision",
    "revision_nr",
    "pfad",
    "generiert",
];
const GENERIERT: &[&str] = &["ist_generiert", "generator", "fachliches_datum"];
const KONVERTIERUNG: &[&str] = &[
    "konverter",
    "version",
    "zeitpunkt",
    "quelle_mtime",
    "guete",
    "konfidenz",
    "sprache",
];
const CHUNK: &[&str] = &[
    "index",
    "sha256",
    "klasse",
    "merkmale",
    "vertrauen",
    "erklaerung",
    "konfidenz",
    "bezug",
    "entschieden_von",
    "aktion",
];

fn typ(w: &Wert) -> &'static str {
    match w {
        Wert::Null => "NoneType",
        Wert::Bool(_) => "bool",
        Wert::Int(_) => "int",
        Wert::Float(_) => "float",
        Wert::Text(_) => "str",
        Wert::Bytes(_) => "bytes",
        Wert::Liste(_) => "list",
        Wert::Tupel(_) => "tuple",
        Wert::Menge(_) => "set",
        Wert::Abbild(_) => "dict",
    }
}

fn nicht_leer(w: &Wert) -> bool {
    match w {
        Wert::Null => false,
        Wert::Bool(w) => *w,
        Wert::Int(n) => *n != 0,
        Wert::Float(n) => *n != 0.0,
        Wert::Text(s) => !s.is_empty(),
        Wert::Bytes(l) => !l.is_empty(),
        Wert::Liste(l) | Wert::Tupel(l) | Wert::Menge(l) => !l.is_empty(),
        Wert::Abbild(p) => !p.is_empty(),
    }
}

fn repr(w: &Wert) -> String {
    match w {
        Wert::Null => "None".into(),
        Wert::Bool(b) => (if *b { "True" } else { "False" }).into(),
        Wert::Float(f) => crate::python::gleitkomma::darstellung(*f),
        Wert::Int(i) => i.to_string(),
        Wert::Text(s) => {
            use std::fmt::Write;
            let quote = if s.contains('\'') && !s.contains('"') {
                '"'
            } else {
                '\''
            };
            let mut aus = quote.to_string();
            for z in s.chars() {
                match z {
                    '\t' => aus.push_str("\\t"),
                    '\n' => aus.push_str("\\n"),
                    '\r' => aus.push_str("\\r"),
                    c if c == quote || c == '\\' => {
                        aus.push('\\');
                        aus.push(c);
                    }
                    c if (c.is_control() || crate::python::text::ist_leerraum(c)) && c != ' ' => {
                        let n = c as u32;
                        if n <= 0xff {
                            let _ = write!(aus, "\\x{n:02x}");
                        } else {
                            let _ = write!(aus, "\\u{n:04x}");
                        }
                    }
                    c => aus.push(c),
                }
            }
            aus.push(quote);
            aus
        }
        Wert::Liste(l) => format!("[{}]", l.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Wert::Tupel(l) => format!(
            "({}{})",
            l.iter().map(repr).collect::<Vec<_>>().join(", "),
            if l.len() == 1 { "," } else { "" }
        ),
        Wert::Abbild(p) => format!(
            "{{{}}}",
            p.iter()
                .map(|(k, v)| format!("{}: {}", repr(k), repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => format!("<{}>", typ(w)),
    }
}

fn ziffern(s: &str, von: usize, n: usize) -> Option<u32> {
    let s = s.get(von..von + n)?;
    if s.bytes().all(|z| z.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn uhrzeit(s: &str, zone: bool) -> Option<u32> {
    let h = ziffern(s, 0, 2)?;
    let mut m = 0;
    let mut sek = 0;
    let mut r = &s[2..];
    let doppelpunkt = r.starts_with(':');
    if !r.is_empty() {
        r = r.strip_prefix(':').unwrap_or(r);
        m = ziffern(r, 0, 2)?;
        r = &r[2..];
        if !r.is_empty() {
            if doppelpunkt {
                r = r.strip_prefix(':')?;
            }
            sek = ziffern(r, 0, 2)?;
            r = &r[2..];
            if !r.is_empty() {
                let bruch = r.strip_prefix(['.', ','])?;
                if bruch.is_empty() || !bruch.bytes().all(|z| z.is_ascii_digit()) {
                    return None;
                }
                if zone && h * 3600 + m * 60 + sek == 86400 {
                    return None;
                }
            }
        }
    }
    let summe = h * 3600 + m * 60 + sek;
    (if zone {
        summe < 86400
    } else {
        h < 24 && m < 60 && sek < 60
    })
    .then_some(summe)
}

fn gueltige_zeit(s: &str) -> bool {
    let s = s.strip_suffix('Z').unwrap_or(s);
    let (uhr, zone) = s
        .split_once(['-', '+'])
        .map_or((s, None), |(u, z)| (u, Some(z)));
    uhrzeit(uhr, false).is_some() && zone.is_none_or(|z| uhrzeit(z, true).is_some())
}

fn schaltjahr(y: u32) -> bool {
    y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400))
}

fn gueltiges_datum(s: &str) -> Option<()> {
    let y = ziffern(s, 0, 4).filter(|&y| y != 0)?;
    let r = &s[4..];
    let erweitert = r.starts_with('-');
    let r = r.strip_prefix('-').unwrap_or(r);
    let rest = if let Some(r) = r.strip_prefix('W') {
        let w = ziffern(r, 0, 2)?;
        let jahr = y - 1;
        let start = (jahr + jahr / 4 - jahr / 100 + jahr / 400) % 7;
        let wochen = if start == 3 || start == 2 && schaltjahr(y) {
            53
        } else {
            52
        };
        if !(1..=wochen).contains(&w) {
            return None;
        }
        let r = &r[2..];
        let tag = if erweitert {
            r.strip_prefix('-')
        } else {
            r.as_bytes()
                .first()
                .filter(|c| c.is_ascii_digit())
                .map(|_| r)
        };
        if let Some(tag) = tag {
            let wochentag = ziffern(tag, 0, 1)?;
            if !(1..=7).contains(&wochentag) {
                return None;
            }
            &tag[1..]
        } else {
            r
        }
    } else {
        let monat = ziffern(r, 0, 2)?;
        let r = &r[2..];
        let r = if erweitert { r.strip_prefix('-')? } else { r };
        let tag = ziffern(r, 0, 2)?;
        let tage = match monat {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => 28 + u32::from(schaltjahr(y)),
            _ => return None,
        };
        if !(1..=tage).contains(&tag) {
            return None;
        }
        &r[2..]
    };
    if let Some(trenner) = rest.chars().next() {
        gueltige_zeit(&rest[trenner.len_utf8()..]).then_some(())
    } else {
        Some(())
    }
}

fn missing(f: &mut Vec<String>, ort: &str, w: &Wert, namen: &[&str]) {
    for name in namen {
        if w.feld(name).is_none() {
            f.push(format!("{ort}.{name}: fehlt"));
        }
    }
}

fn optional(f: &mut Vec<String>, ort: &str, w: &Wert, name: &str, t: &str) {
    match w.feld(name).unwrap_or(&Wert::Null) {
        Wert::Null => {}
        Wert::Text(s) if s.is_empty() => f.push(format!("{ort}.{name}: leerer Text statt null")),
        v if typ(v) != t => f.push(format!("{ort}.{name}: Typ {} unerwartet", typ(v))),
        _ => {}
    }
}

fn datum(f: &mut Vec<String>, ort: &str, w: &Wert, name: &str) {
    optional(f, ort, w, name, "str");
    if let Some(s) = w
        .feld(name)
        .and_then(Wert::als_text)
        .filter(|s| !s.is_empty())
        && gueltiges_datum(&trim(s).replace('Z', "+00:00")).is_none()
    {
        f.push(format!("{ort}.{name}: kein ISO-8601"));
    }
}

fn herkunft(f: &mut Vec<String>, h: &Wert) {
    if !matches!(h, Wert::Abbild(_)) {
        f.push("herkunft: fehlt oder kein Objekt".into());
        return;
    }
    missing(f, "herkunft", h, HERKUNFT);
    let s = h.feld("system").unwrap_or(&Wert::Null);
    if !matches!(
        s.als_text(),
        Some("wiki" | "dokumentablage" | "bench" | "datei")
    ) {
        f.push(format!("herkunft.system: {} unbekannt", repr(s)));
    }
    if !h.feld("quelle_id").is_some_and(nicht_leer) {
        f.push("herkunft.quelle_id: fehlt".into());
    }
    for k in ["url", "titel", "autor", "revision", "pfad"] {
        optional(f, "herkunft", h, k, "str");
    }
    for k in ["erstellt_am", "geaendert_am"] {
        datum(f, "herkunft", h, k);
    }
    optional(f, "herkunft", h, "revision_nr", "int");
    let ort = "herkunft.generiert";
    if let Some(g @ Wert::Abbild(_)) = h.feld("generiert") {
        missing(f, ort, g, GENERIERT);
        if !matches!(g.feld("ist_generiert"), Some(Wert::Bool(_))) {
            f.push(format!("{ort}.ist_generiert: kein Wahrheitswert"));
        }
        optional(f, ort, g, "generator", "str");
        datum(f, ort, g, "fachliches_datum");
    } else {
        f.push(format!("{ort}: fehlt oder kein Objekt"));
    }
}

fn konfidenz(w: &Wert) -> bool {
    daten::zahl(w).is_some_and(|x| (0.0..=1.0).contains(&x))
}

fn konvertierung(f: &mut Vec<String>, k: &Wert) {
    let ort = "konvertierung";
    if !matches!(k, Wert::Abbild(_)) {
        f.push(format!("{ort}: fehlt oder kein Objekt"));
        return;
    }
    missing(f, ort, k, KONVERTIERUNG);
    if !k.feld("konverter").is_some_and(nicht_leer) {
        f.push(format!("{ort}.konverter: fehlt"));
    }
    for name in ["version", "sprache"] {
        optional(f, ort, k, name, "str");
    }
    for name in ["zeitpunkt", "quelle_mtime"] {
        datum(f, ort, k, name);
    }
    if let Some(g) = k.feld("guete").filter(|v| !matches!(v, Wert::Null))
        && !matches!(g.als_text(), Some("GOOD" | "FAIR" | "POOR"))
    {
        f.push(format!("{ort}.guete: {} unbekannt", repr(g)));
    }
    if k.feld("konfidenz")
        .is_some_and(|v| !matches!(v, Wert::Null) && !konfidenz(v))
    {
        f.push(format!("{ort}.konfidenz: nicht in 0..1"));
    }
}

fn bewertung(f: &mut Vec<String>, b: &Wert) {
    if matches!(b, Wert::Null) {
        return;
    }
    if !matches!(b, Wert::Abbild(_)) {
        f.push("bewertung: kein Objekt".into());
        return;
    }
    let klasse = b.feld("klasse").unwrap_or(&Wert::Null);
    if daten::rang(klasse).is_none() {
        f.push(format!("bewertung.klasse: {} unbekannt", repr(klasse)));
    }
    if !b
        .feld("vertrauen")
        .is_some_and(|v| matches!(v, Wert::Bool(_)) || konfidenz(v))
    {
        f.push("bewertung.vertrauen: nicht in 0..1".into());
    }
    if let Some(cs) = b.feld("chunks").and_then(Wert::als_liste) {
        for (i, c) in cs.iter().enumerate() {
            let ort = format!("bewertung.chunks[{i}]");
            missing(f, &ort, c, CHUNK);
            if c.feld("klasse").and_then(daten::rang).is_none() {
                f.push(format!("{ort}.klasse: unbekannt"));
            }
            if !matches!(
                c.feld("aktion").and_then(Wert::als_text),
                Some(
                    "keine"
                        | "loeschen"
                        | "zusammenfuehren"
                        | "abwerten"
                        | "neu_konvertieren"
                        | "mensch"
                )
            ) {
                f.push(format!("{ort}.aktion: unbekannt"));
            }
        }
    }
}

/// Gibt Schemafehler als geordnete Liste zurück.
pub fn pruefe(d: &Wert) -> Wert {
    if !matches!(d, Wert::Abbild(_)) {
        return liste([text("Sidecar ist kein Objekt")]);
    }
    let mut f = Vec::new();
    let n = &Wert::Null;
    let schema = d.feld("schema").unwrap_or(n);
    if schema.als_text() != Some("wb-sidecar/1") {
        f.push(format!("schema: {} statt wb-sidecar/1", repr(schema)));
    }
    // allow: Doppelte Verneinung spiegelt den Python-Originalausdruck.
    #[allow(clippy::nonminimal_bool)]
    if !d
        .feld("datei")
        .and_then(Wert::als_text)
        .is_some_and(|s| !s.is_empty())
    {
        f.push("datei: fehlt".into());
    }
    if !d
        .feld("inhalt_sha256")
        .and_then(Wert::als_text)
        .is_some_and(|s| {
            let s = s.strip_suffix('\n').unwrap_or(s);
            s.len() == 64 && s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
        })
    {
        f.push("inhalt_sha256: kein SHA-256".into());
    }
    herkunft(&mut f, d.feld("herkunft").unwrap_or(n));
    konvertierung(&mut f, d.feld("konvertierung").unwrap_or(n));
    if d.feld("bewertung").is_none() {
        f.push("bewertung: fehlt (null erwartet)".into());
    }
    bewertung(&mut f, d.feld("bewertung").unwrap_or(n));
    liste(f.into_iter().map(text))
}
