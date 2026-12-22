//! Aussagemerkmale aus Text (Hebel V2): Zahlen mit Einheit, Daten, Verneinung, Geltungsbereich.
//!
//! Bildet `processors/vertrauen/aussagen.py` nach. Die Muster mit Lookaround (`_ZAHL_EINHEIT`, `_ZAHL`) laufen auf
//! dem Python-kompatiblen Scanner in `text::regex`.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use crate::python::text::{casefold, leerraum_vereinheitlichen};
use crate::text::regex::{Flags, Regex, schnitt, zeichen};
use crate::vertrag::{Ergebnis, Fehler};

/// Einheiten in der Einfügereihenfolge des Python-Wörterbuchs `_EINHEITEN`.
#[rustfmt::skip]
const EINHEITEN: &[(&str, &str)] = &[
    ("tag", "tag"), ("tage", "tag"), ("tagen", "tag"), ("day", "tag"), ("days", "tag"),
    ("stunde", "std"), ("stunden", "std"), ("std", "std"), ("hour", "std"), ("hours", "std"),
    ("minute", "min"), ("minuten", "min"), ("min", "min"), ("minutes", "min"),
    ("woche", "woche"), ("wochen", "woche"), ("week", "woche"), ("weeks", "woche"),
    ("monat", "monat"), ("monate", "monat"), ("monaten", "monat"), ("month", "monat"),
    ("months", "monat"), ("jahr", "jahr"), ("jahre", "jahr"), ("jahren", "jahr"),
    ("year", "jahr"), ("years", "jahr"), ("gb", "gb"), ("mb", "mb"), ("tb", "tb"), ("kb", "kb"),
    ("prozent", "%"), ("%", "%"), ("percent", "%"), ("euro", "eur"), ("eur", "eur"),
    ("€", "eur"), ("usd", "usd"), ("chf", "chf"), ("sekunden", "sek"), ("sek", "sek"),
    ("seconds", "sek"), ("mal", "mal"), ("times", "mal"), ("stück", "stueck"),
    ("stueck", "stueck"), ("pieces", "stueck"),
];

const MONATE: &str = "januar|februar|märz|maerz|april|mai|juni|juli|august|september|oktober|november|dezember|\
january|february|march|may|june|july|october|december";

/// `re.escape` von Python 3.7+: nur Sonderzeichen erhalten einen Rückstrich.
pub fn escape(text: &str) -> String {
    let mut aus = String::with_capacity(text.len());
    for z in text.chars() {
        if "()[]{}?*+-|^$\\.&~# \t\n\r\u{b}\u{c}".contains(z) {
            aus.push('\\');
        }
        aus.push(z);
    }
    aus
}

fn muster(text: &str, flags: Flags) -> Regex {
    // Die Muster sind feste Zeichenketten; die Tests übersetzen jedes einmal.
    Regex::mit_flags(text, flags).expect("festes Muster")
}

static ZAHL_EINHEIT: LazyLock<Regex> = LazyLock::new(|| {
    let mut einheiten: Vec<String> = EINHEITEN.iter().map(|(k, _)| escape(k)).collect();
    // Stabil nach Länge absteigend, wie `sorted(..., key=len, reverse=True)`.
    einheiten.sort_by_key(|e| std::cmp::Reverse(e.chars().count()));
    muster(
        &format!(r"(\d+(?:[.,]\d+)?)\s*({})(?![^\W\d_])", einheiten.join("|")),
        Flags::I,
    )
});

static DATUM: LazyLock<Regex> = LazyLock::new(|| {
    muster(
        &format!(
            r"\b\d{{4}}-\d{{2}}-\d{{2}}\b|\b\d{{1,2}}\.\d{{1,2}}\.\d{{2,4}}\b|\b\d{{1,2}}/\d{{1,2}}/\d{{2,4}}\b|\b(?:{MONATE})\s+\d{{4}}\b"
        ),
        Flags::I,
    )
});

static NEGATION: LazyLock<Regex> = LazyLock::new(|| {
    muster(
        r"\b(?:nicht|kein(?:e[nmrs]?)?|niemals|nie|ohne|not|no|never|without|cannot)\b|n't\b",
        Flags::I,
    )
});

static GELTUNG: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"\b(?:geschäfts)?jahr\s+(\d{4})\b",
        r"\b(?:fy|year)\s*(\d{4})\b",
        r"\bq[1-4]\s*(\d{4})\b",
        r"\b(?:gültig|gilt|giltig)\s+(?:nur\s+)?(?:für|ab|bis)\s+([^.;,\n]{1,40})",
        r"\b(?:valid|applies)\s+(?:for|from|until|to)\s+([^.;,\n]{1,40})",
        r"\b(?:nur\s+für|only\s+for)\s+([^.;,\n]{1,40})",
    ]
    .iter()
    .map(|m| muster(m, Flags::I))
    .collect()
});

/// Nur eigenständige Zahlen: Ziffern in Bezeichnern wie Projekt004x oder INC0012345 gehören zur Aussage.
static ZAHL: LazyLock<Regex> =
    LazyLock::new(|| muster(r"(?<![\w.,])\d+(?:[.,]\d+)*(?![\w])", Flags::KEINE));

static SATZ: LazyLock<Regex> = LazyLock::new(|| muster(r"(?<=[.!?])\s+", Flags::KEINE));

/// Übersetzt alle Muster einmal; Fehler zeigen ein ungültiges festes Muster.
pub fn pruefe_muster() -> Ergebnis<()> {
    for r in [&*ZAHL_EINHEIT, &*DATUM, &*NEGATION, &*ZAHL, &*SATZ] {
        let _ = r.gruppen();
    }
    for r in GELTUNG.iter() {
        let _ = r.gruppen();
    }
    Ok(())
}

fn wert(s: &str) -> String {
    s.replace(',', ".").trim_end_matches('.').to_owned()
}

/// Wörterbuchwert zu einer kleingeschriebenen Einheit (`_EINHEITEN[einheit.casefold()]`).
fn einheit_zu_schluessel(einheit: &str) -> Ergebnis<&'static str> {
    let gefaltet = casefold(einheit);
    EINHEITEN
        .iter()
        .find(|(k, _)| *k == gefaltet)
        .map(|(_, v)| *v)
        .ok_or_else(|| Fehler::neu(format!("KeyError: {gefaltet:?}")))
}

/// Zahlen mit Einheit als `{Einheit: Menge der Werte}` in Einfügereihenfolge.
pub fn werte(text: &[char]) -> Ergebnis<Vec<(&'static str, BTreeSet<String>)>> {
    let mut erg: Vec<(&'static str, BTreeSet<String>)> = Vec::new();
    for t in ZAHL_EINHEIT.alle(text) {
        let (Some(zahl), Some(einheit)) = (t.gruppe(1), t.gruppe(2)) else {
            continue;
        };
        let schluessel = einheit_zu_schluessel(&schnitt(text, einheit.0, einheit.1))?;
        let wert = wert(&schnitt(text, zahl.0, zahl.1));
        match erg.iter_mut().find(|(k, _)| *k == schluessel) {
            Some((_, menge)) => {
                menge.insert(wert);
            }
            None => erg.push((schluessel, BTreeSet::from([wert]))),
        }
    }
    Ok(erg)
}

pub fn daten(text: &[char]) -> BTreeSet<String> {
    DATUM
        .alle(text)
        .iter()
        .map(|t| leerraum_vereinheitlichen(&casefold(&schnitt(text, t.start(), t.ende()))))
        .collect()
}

pub fn verneinungen(text: &[char]) -> usize {
    NEGATION.alle(text).len()
}

/// Menge normalisierter Geltungsangaben (Jahr, Quartal, "gilt für ...", "valid for ...").
pub fn geltung(text: &[char]) -> BTreeSet<String> {
    let mut erg = BTreeSet::new();
    for muster in GELTUNG.iter() {
        for t in muster.alle(text) {
            let Some(nr) = t.letzte else { continue };
            let Some((a, b)) = t.gruppe(nr) else { continue };
            let norm = leerraum_vereinheitlichen(&casefold(&schnitt(text, a, b)));
            erg.insert(norm.trim_end_matches([' ', '.']).to_owned());
        }
    }
    erg
}

/// Text ohne Zahlen, Daten und Geltungsangaben, damit nur die Aussage selbst verglichen wird.
pub fn maskiert(text: &str) -> String {
    let mut text = text.to_owned();
    for muster in GELTUNG.iter() {
        text = muster.ersetze(&zeichen(&text), " ");
    }
    let ohne_datum = DATUM.ersetze(&zeichen(&text), "#");
    ZAHL.ersetze(&zeichen(&ohne_datum), "#")
}

/// Alle Zahlen, die nicht an eine bekannte Einheit gebunden sind und nicht Teil eines Datums sind.
pub fn zahlen_ohne_einheit(text: &[char]) -> BTreeSet<String> {
    let ohne_datum = DATUM.ersetze(text, " ");
    let rest = ZAHL_EINHEIT.ersetze(&zeichen(&ohne_datum), " ");
    ZAHL.alle_texte(&zeichen(&rest))
        .iter()
        .map(|z| wert(z))
        .collect()
}

/// `SATZ.split(text)` des Zweitspeichers.
pub fn saetze_teilen(text: &[char]) -> Vec<String> {
    SATZ.teile(text)
}

/// Rückgabe von `aenderungen(a, b)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aenderungen {
    pub geaenderte_einheiten: Vec<&'static str>,
    pub daten_anders: bool,
    pub negation_anders: bool,
    pub geltung_anders: bool,
    pub zahl_ohne_einheit_anders: bool,
}

/// Vergleicht zwei Texte und nennt, was sich geändert hat.
pub fn aenderungen(a: &str, b: &str, strikt_geltung: bool) -> Ergebnis<Aenderungen> {
    let (za, zb) = (zeichen(a), zeichen(b));
    let (wa, wb) = (werte(&za)?, werte(&zb)?);
    let mut geaendert: Vec<&'static str> = wa
        .iter()
        .filter_map(|(k, mengen_a)| {
            wb.iter()
                .find(|(k2, _)| k2 == k)
                .filter(|(_, mengen_b)| mengen_a != mengen_b)
                .map(|_| *k)
        })
        .collect();
    geaendert.sort_unstable();
    let (da, db) = (daten(&za), daten(&zb));
    let (ga, gb) = (geltung(&za), geltung(&zb));
    let geltung_anders = !ga.is_empty()
        && !gb.is_empty()
        && if strikt_geltung {
            ga.is_disjoint(&gb)
        } else {
            ga != gb
        };
    Ok(Aenderungen {
        geaenderte_einheiten: geaendert,
        daten_anders: !da.is_empty() && !db.is_empty() && da != db,
        negation_anders: verneinungen(&za) != verneinungen(&zb),
        geltung_anders,
        zahl_ohne_einheit_anders: zahlen_ohne_einheit(&za) != zahlen_ohne_einheit(&zb),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muster_uebersetzen() {
        pruefe_muster().unwrap();
    }

    #[test]
    fn zahlen_mit_einheit_und_ohne() {
        let z =
            zeichen("Frist 14 Tage, 3,5 % Zins, Ticket INC0012 und 7. Q3 2025 gilt für Berlin.");
        let w = werte(&z).unwrap();
        assert_eq!(w[0].0, "tag");
        assert_eq!(w[0].1, BTreeSet::from(["14".to_owned()]));
        assert_eq!(w[1].0, "%");
        assert_eq!(w[1].1, BTreeSet::from(["3.5".to_owned()]));
        assert_eq!(
            geltung(&z),
            BTreeSet::from(["2025".to_owned(), "berlin".to_owned()])
        );
    }

    #[test]
    fn fehlende_zuordnung_ist_ein_fehler_wie_der_keyerror() {
        // `ı` (U+0131) gilt unter re.I als `i`, hat aber keine Einheit im Wörterbuch.
        assert!(werte(&zeichen("5 tımes")).is_err());
    }
}
