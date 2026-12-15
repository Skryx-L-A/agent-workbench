//! The marking of AI content per customer (A77, contract section 10.2) and the draft marking (A78, section 10.3).
//!
//! `kennzeichnung` is the one function behind stage 16 of the gate and behind the check of the gate before a commit.

use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization as _;

use crate::code::Code;
use crate::eingabe::{Datei, DateiArt};
use crate::fund::{Art, Fund};
use crate::pflichten::{Ort, Regel};
use crate::text::literal_bytes;

/// The first line of every result that no human has accepted.
pub const MARKE: &str = "Entwurf, KI-unterstützt";

const DOKU: [&str; 6] = ["md", "markdown", "rst", "adoc", "asciidoc", "txt"];
const QUELLTEXT: [&str; 25] = [
    "rs", "c", "h", "cc", "cpp", "hpp", "cs", "java", "kt", "go", "py", "js", "mjs", "cjs", "ts",
    "tsx", "jsx", "swift", "m", "rb", "php", "sh", "ps1", "sql", "scala",
];

/// The place a file belongs to by the ending of its file name (without ASCII case); `None` for every other file.
#[must_use]
pub fn ort_von(pfad: &str) -> Option<Ort> {
    let name = pfad.rsplit('/').next()?;
    let (_, endung) = name.rsplit_once('.')?;
    let endung = endung.to_ascii_lowercase();
    if DOKU.contains(&endung.as_str()) {
        Some(Ort::Doku)
    } else if QUELLTEXT.contains(&endung.as_str()) {
        Some(Ort::Quelltext)
    } else {
        None
    }
}

/// The files of `dateien` (with the index they carry in the input) that lack the text of the rule. A deleted file has no
/// content and no finding.
pub(crate) fn kennzeichnung_indiziert(
    regel: Option<&Regel>,
    dateien: &[(usize, &Datei)],
) -> Vec<Fund> {
    let Some(regel) = regel.filter(|r| r.an) else {
        return Vec::new();
    };
    let suche = literal_bytes(regel.text.as_bytes());
    dateien
        .iter()
        .filter(|(_, d)| d.art != DateiArt::Geloescht)
        .filter_map(|(i, d)| {
            let ort = ort_von(&d.pfad).filter(|o| regel.orte.contains(o))?;
            let inhalt = d.inhalt.as_deref()?;
            let steht = suche.is_match(inhalt);
            let art = match ort {
                Ort::Doku => Art::Doku,
                Ort::Quelltext => Art::Quelltext,
            };
            (!steht)
                .then(|| Fund::in_aenderung(Code::KennzeichnungFehlt, *i, &d.pfad, None, art, None))
        })
        .collect()
}

/// The findings for the changes `dateien`: each new or changed file of the places of the rule whose content lacks the text of
/// the rule byte for byte, with `aenderung` as the index in `dateien`. Rule `None` or `an` false: no finding.
#[must_use]
pub fn kennzeichnung(regel: Option<&Regel>, dateien: &[Datei]) -> Vec<Fund> {
    let indiziert: Vec<(usize, &Datei)> = dateien.iter().enumerate().collect();
    kennzeichnung_indiziert(regel, &indiziert)
}

/// True when the text starts with the marking line.
fn beginnt_mit_marke(text: &str) -> bool {
    text.strip_prefix(MARKE)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\n'))
}

/// The text with the draft marking: with `an` false it stays as it is; with `an` true and not accepted it starts with the line
/// [`MARKE`] exactly once, also when called again; once accepted that line is gone.
#[must_use]
pub fn markiere(an: bool, abgenommen: bool, text: &str) -> String {
    if !an {
        return text.to_owned();
    }
    let vorhanden = beginnt_mit_marke(text);
    match (abgenommen, vorhanden) {
        (false, false) => format!("{MARKE}\n{text}"),
        (true, true) => text[MARKE.len()..]
            .strip_prefix('\n')
            .unwrap_or("")
            .to_owned(),
        _ => text.to_owned(),
    }
}

/// How many lines at the top of a file stage 17 searches for the draft marking.
const MARKE_ZEILEN: usize = 5;

/// What may stand before the marking in its line, besides white space, in any number and order. The longer sign comes first when
/// a shorter one is its start (`///` and `//!` before `//`, `/*!` before `/*`).
const VORSPANN: [&str; 13] = [
    "///", "//!", "//", "/*!", "/*", "<!--", "--", "#", ";", "%", "*", ">", "'",
];

/// What may stand behind the marking in its line, besides white space: one closing sign of a comment.
const SCHLUSS: [&str; 2] = ["-->", "*/"];

/// True when the line holds exactly the draft marking: behind white space and signs of a comment or of markup, and followed only
/// by white space or one closing sign.
fn zeile_ist_marke(zeile: &str) -> bool {
    let mut rest = zeile.trim_start();
    while let Some(weiter) = VORSPANN.iter().find_map(|v| rest.strip_prefix(v)) {
        rest = weiter.trim_start();
    }
    rest.strip_prefix(MARKE).is_some_and(|nach| {
        let nach = nach.trim();
        nach.is_empty() || SCHLUSS.contains(&nach)
    })
}

/// The number (from 1) of the first of the first five lines of a file that is the draft marking, or `None`. Before the
/// comparison a byte order mark at the start falls away, the line is brought to NFC, and `CRLF` counts as `LF`. Stage 17 uses it.
#[must_use]
pub fn marke_zeile(text: &str) -> Option<usize> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    text.split('\n')
        .take(MARKE_ZEILEN)
        .position(|zeile| zeile_ist_marke(&zeile.nfc().collect::<String>()))
        .map(|i| i + 1)
}

/// True when one of the first five lines of a file is the draft marking (see [`marke_zeile`]); before the line stand only white
/// space and signs of a comment or of markup, behind it only white space or a closing sign (`*/`, `-->`).
#[must_use]
pub fn erste_zeile_ist_marke(text: &str) -> bool {
    marke_zeile(text).is_some()
}

/// Who calls the acceptance. The caller is measured by the stage that serves the call, never read from a result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aufrufer {
    /// A human at his own keyboard.
    Mensch,
    /// An agent.
    Agent,
    /// A caller that was not measured.
    Unbekannt,
}

fn pseudonym_gueltig(s: &str) -> bool {
    s.strip_prefix("ps_").is_some_and(|h| {
        h.len() == 32
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

/// The acceptance of a result by a human: the log line `entwurf.abgenommen` without its chain fields. `handelnd` is the
/// pseudonym of the human (`ps_` and 32 hex digits), `inhalt` the SHA-256 of the result (64 hex digits).
///
/// # Errors
/// `et.abnahme_agent` for an agent, a caller that was not measured and a human without a pseudonym; `et.eingabe` for a
/// pseudonym or a hash of the wrong form.
pub fn abnehmen(
    aufrufer: Aufrufer,
    handelnd: Option<&str>,
    inhalt: &str,
) -> Result<Map<String, Value>, Code> {
    let (Aufrufer::Mensch, Some(handelnd)) = (aufrufer, handelnd) else {
        return Err(Code::AbnahmeAgent);
    };
    if !pseudonym_gueltig(handelnd) || !crate::form::hash_gueltig(inhalt) || inhalt.len() != 64 {
        return Err(Code::Eingabe);
    }
    let mut zeile = Map::new();
    zeile.insert("aktionsname".to_owned(), Value::from("entwurf.abgenommen"));
    zeile.insert("ergebnis".to_owned(), Value::from("abgenommen"));
    zeile.insert("fassung".to_owned(), Value::from(2));
    zeile.insert("handelnd".to_owned(), Value::from(handelnd));
    zeile.insert("inhalt".to_owned(), Value::from(inhalt));
    Ok(zeile)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datei(pfad: &str, inhalt: &str) -> Datei {
        Datei {
            pfad: pfad.to_owned(),
            art: DateiArt::Neu,
            inhalt: Some(inhalt.as_bytes().to_vec()),
        }
    }

    fn regel(an: bool, orte: &[Ort]) -> Regel {
        Regel {
            an,
            text: "Wurde unter Verwendung von KI erstellt.".to_owned(),
            orte: orte.to_vec(),
        }
    }

    #[test]
    fn orte_nach_der_endung() {
        for p in [
            "a.md",
            "docs/a.MD",
            "a.markdown",
            "a.rst",
            "a.adoc",
            "a.asciidoc",
            "a/b.txt",
            "README.MD",
            ".md",
        ] {
            assert_eq!(ort_von(p), Some(Ort::Doku), "{p}");
        }
        for p in [
            "a.rs", "a.c", "a.h", "a.cc", "a.cpp", "a.hpp", "a.cs", "a.java", "a.kt", "a.go",
            "a.py", "a.js", "a.mjs", "a.cjs", "a.ts", "a.tsx", "a.jsx", "a.swift", "a.m", "a.rb",
            "a.php", "a.sh", "a.ps1", "a.sql", "a.scala", "A.RS",
        ] {
            assert_eq!(ort_von(p), Some(Ort::Quelltext), "{p}");
        }
        for p in [
            "Makefile",
            "a.json",
            "a.yaml",
            "a.png",
            "a.mdx",
            "md",
            "a.md/b",
            "docs.md/x",
            "a.rs.bak",
            "a.",
            "",
        ] {
            assert_eq!(ort_von(p), None, "{p:?}");
        }
    }

    #[test]
    fn kennzeichnung_je_ort() {
        let dateien = [
            datei("docs/a.md", "x\n"),
            datei("src/a.rs", "x\n"),
            datei("daten.json", "{}\n"),
            datei("README.MD", "x\n"),
            datei("Makefile", "x\n"),
        ];
        let f = kennzeichnung(Some(&regel(true, &[Ort::Quelltext])), &dateien);
        assert_eq!(f.len(), 1);
        assert_eq!(
            (f[0].aenderung, f[0].art, f[0].datei.as_deref(), f[0].zeile),
            (Some(1), Art::Quelltext, Some("src/a.rs"), None)
        );
        assert_eq!(
            (f[0].stufe, f[0].eintrag, f[0].commit),
            (Code::KennzeichnungFehlt, None, None)
        );
        let f = kennzeichnung(Some(&regel(true, &[Ort::Doku])), &dateien);
        assert_eq!(
            f.iter().map(|x| (x.aenderung, x.art)).collect::<Vec<_>>(),
            [(Some(0), Art::Doku), (Some(3), Art::Doku)]
        );
        let f = kennzeichnung(Some(&regel(true, &[Ort::Doku, Ort::Quelltext])), &dateien);
        assert_eq!(
            f.iter().map(|x| x.aenderung).collect::<Vec<_>>(),
            [Some(0), Some(1), Some(3)]
        );
    }

    #[test]
    fn der_text_steht_byte_genau_im_inhalt() {
        let r = regel(true, &[Ort::Doku]);
        assert_eq!(
            kennzeichnung(
                Some(&r),
                &[datei(
                    "a.md",
                    "x\nWurde unter Verwendung von KI erstellt.\n"
                )]
            )
            .len(),
            0
        );
        assert_eq!(
            kennzeichnung(
                Some(&r),
                &[datei("a.md", "Wurde unter Verwendung von KI erstellt.")]
            )
            .len(),
            0
        );
        assert_eq!(
            kennzeichnung(
                Some(&r),
                &[datei("a.md", "wurde unter Verwendung von KI erstellt.\n")]
            )
            .len(),
            1
        );
        assert_eq!(
            kennzeichnung(
                Some(&r),
                &[datei("a.md", "Wurde unter Verwendung von KI erstellt\n")]
            )
            .len(),
            1
        );
        assert_eq!(kennzeichnung(Some(&r), &[datei("a.md", "")]).len(), 1);
        let hex = Datei {
            pfad: "a.md".to_owned(),
            art: DateiArt::Neu,
            inhalt: Some(vec![0xff, 0x00]),
        };
        assert_eq!(kennzeichnung(Some(&r), &[hex]).len(), 1);
        let mut mit_bytes = b"\xff".to_vec();
        mit_bytes.extend_from_slice(r.text.as_bytes());
        let d = Datei {
            pfad: "a.md".to_owned(),
            art: DateiArt::Geaendert,
            inhalt: Some(mit_bytes),
        };
        assert_eq!(kennzeichnung(Some(&r), &[d]).len(), 0);
    }

    #[test]
    fn ohne_regel_aus_oder_geloescht_kein_fund() {
        let d = datei("a.md", "x");
        assert_eq!(kennzeichnung(None, std::slice::from_ref(&d)).len(), 0);
        assert_eq!(
            kennzeichnung(Some(&regel(false, &[Ort::Doku])), std::slice::from_ref(&d)).len(),
            0
        );
        let weg = Datei {
            pfad: "a.md".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: None,
        };
        assert_eq!(
            kennzeichnung(Some(&regel(true, &[Ort::Doku])), &[weg]).len(),
            0
        );
        assert_eq!(
            kennzeichnung(Some(&regel(true, &[Ort::Doku])), &[]).len(),
            0
        );
        let ohne_inhalt = Datei {
            pfad: "a.md".to_owned(),
            art: DateiArt::Neu,
            inhalt: None,
        };
        assert_eq!(
            kennzeichnung(Some(&regel(true, &[Ort::Doku])), &[ohne_inhalt]).len(),
            0
        );
    }

    #[test]
    fn indizes_bleiben_die_der_eingabe() {
        let a = datei("a.md", "x");
        let b = datei("b.md", "x");
        let f = kennzeichnung_indiziert(Some(&regel(true, &[Ort::Doku])), &[(4, &a), (9, &b)]);
        assert_eq!(
            f.iter().map(|x| x.aenderung).collect::<Vec<_>>(),
            [Some(4), Some(9)]
        );
    }

    #[test]
    fn markierung_nach_abschnitt_10_3() {
        assert_eq!(markiere(false, false, "Ergebnis.\n"), "Ergebnis.\n");
        assert_eq!(markiere(false, true, "Ergebnis.\n"), "Ergebnis.\n");
        assert_eq!(
            markiere(false, false, "Entwurf, KI-unterstützt\nx"),
            "Entwurf, KI-unterstützt\nx"
        );
        assert_eq!(
            markiere(true, false, "Ergebnis.\n"),
            "Entwurf, KI-unterstützt\nErgebnis.\n"
        );
        let einmal = markiere(true, false, "Ergebnis.\n");
        assert_eq!(markiere(true, false, &einmal), einmal);
        assert_eq!(
            markiere(true, false, "Entwurf, KI-unterstützt"),
            "Entwurf, KI-unterstützt"
        );
        assert_eq!(
            markiere(true, false, "Entwurf, KI-unterstützt später\n"),
            "Entwurf, KI-unterstützt\nEntwurf, KI-unterstützt später\n"
        );
        assert_eq!(
            markiere(true, true, "Entwurf, KI-unterstützt\nErgebnis.\n"),
            "Ergebnis.\n"
        );
        assert_eq!(markiere(true, true, "Entwurf, KI-unterstützt"), "");
        assert_eq!(markiere(true, true, "Ergebnis.\n"), "Ergebnis.\n");
        assert_eq!(
            markiere(true, true, "Entwurf, KI-unterstützt später\n"),
            "Entwurf, KI-unterstützt später\n"
        );
        assert_eq!(markiere(true, true, "Entwurf, KI-unterstützt\n\nx"), "\nx");
        assert_eq!(markiere(true, false, ""), "Entwurf, KI-unterstützt\n");
    }

    #[test]
    fn die_erste_zeile_ist_die_marke() {
        for t in [
            "Entwurf, KI-unterstützt\nx",
            "Entwurf, KI-unterstützt",
            "# Entwurf, KI-unterstützt\nx = 1\n",
            "// Entwurf, KI-unterstützt\n",
            "  -- Entwurf, KI-unterstützt\r\nx",
            "; Entwurf, KI-unterstützt\n",
            " * Entwurf, KI-unterstützt\n",
            "/* Entwurf, KI-unterstützt */\n",
            "<!-- Entwurf, KI-unterstützt -->\n",
            "Entwurf, KI-unterstützt  \n",
            "#Entwurf, KI-unterstützt\n",
        ] {
            assert!(erste_zeile_ist_marke(t), "{t:?}");
            assert_eq!(marke_zeile(t), Some(1), "{t:?}");
        }
        for t in [
            "",
            "Ergebnis.\n\n\n\n\nEntwurf, KI-unterstützt\n",
            "Entwurf, KI-unterstützt später\n",
            "Vorab Entwurf, KI-unterstützt\n",
            "entwurf, ki-unterstützt\n",
            "Entwurf, KI-unterstuetzt\n",
            "x # Entwurf, KI-unterstützt\n",
        ] {
            assert!(!erste_zeile_ist_marke(t), "{t:?}");
        }
    }

    /// The marking behind every sign of the lead-in, one by one, and behind a run of them.
    #[test]
    fn jedes_zeichen_des_vorspanns_zaehlt() {
        for v in [
            "///", "//!", "//", "/*!", "/*", "/**", "<!--", "--", "#", "##", "######", ";", "%",
            "*", ">", "'", "# #", "> >", "/// *", " \t ", "//  #  ;",
        ] {
            for t in [
                format!("{v} {MARKE}"),
                format!("{v}{MARKE}"),
                format!("{v} {MARKE}\nx\n"),
                format!("{v} {MARKE}  \r\nx\r\n"),
            ] {
                assert_eq!(marke_zeile(&t), Some(1), "{t:?}");
            }
        }
        for v in [
            "x", "!", "?", "\"", "`", "=", "x #", "- ", "/ /", "<!-", "\u{200b}",
        ] {
            let t = format!("{v} {MARKE}\n");
            assert_eq!(marke_zeile(&t), None, "{t:?}");
        }
    }

    /// Behind the marking only white space or one closing sign may stand.
    #[test]
    fn hinter_der_marke_nur_leerraum_oder_ein_schlusszeichen() {
        for nach in [
            "",
            " ",
            "\t ",
            "\r",
            "-->",
            " -->",
            "*/",
            " */ ",
            "\t-->\t\r",
        ] {
            let t = format!("<!-- {MARKE}{nach}\n");
            assert_eq!(marke_zeile(&t), Some(1), "{t:?}");
        }
        for nach in [
            ".", " x", "x", "--> x", "*/ */", "-->-->", "/", " ->", "*", " --", "? ", "-->*/",
        ] {
            let t = format!("<!-- {MARKE}{nach}\n");
            assert_eq!(marke_zeile(&t), None, "{t:?}");
        }
    }

    #[test]
    fn die_marke_steht_in_den_ersten_fuenf_zeilen() {
        let m = format!("# {MARKE}");
        for stelle in 1..=5 {
            let mut zeilen: [String; 7] = std::array::from_fn(|_| "x".to_owned());
            zeilen[stelle - 1] = m.clone();
            let t = zeilen.join("\n");
            assert_eq!(marke_zeile(&t), Some(stelle), "{t:?}");
            assert!(erste_zeile_ist_marke(&t));
        }
        for stelle in [6, 7, 100] {
            let mut zeilen = vec!["x".to_owned(); stelle];
            zeilen[stelle - 1] = m.clone();
            let t = zeilen.join("\n");
            assert_eq!(marke_zeile(&t), None, "{stelle}");
            assert!(!erste_zeile_ist_marke(&t));
        }
        // the first of two marks is the one named
        let t = format!("x\n{m}\ny\n{m}\n");
        assert_eq!(marke_zeile(&t), Some(2));
        // lines are cut at LF only; a lone CR does not count as a line
        let t = format!("a\rb\r{m}\n");
        assert_eq!(marke_zeile(&t), None);
        // a blank line is a line
        assert_eq!(marke_zeile(&format!("\n\n\n\n{MARKE}\n")), Some(5));
        assert_eq!(marke_zeile(&format!("\n\n\n\n\n{MARKE}\n")), None);
    }

    #[test]
    fn vorspann_bom_shebang_und_front_matter() {
        // a byte order mark at the start of the text
        assert_eq!(marke_zeile(&format!("\u{feff}{MARKE}\nx")), Some(1));
        assert_eq!(marke_zeile(&format!("\u{feff}# {MARKE}\nx")), Some(1));
        assert_eq!(marke_zeile(&format!("\u{feff}\u{feff}{MARKE}\nx")), None);
        // a byte order mark inside the text is no lead-in
        assert_eq!(marke_zeile(&format!("x\n\u{feff}{MARKE}\n")), None);
        assert_eq!(marke_zeile(&format!("# \u{feff}{MARKE}\n")), None);
        // heading and doc comment
        assert_eq!(marke_zeile(&format!("## {MARKE}\nx")), Some(1));
        assert_eq!(marke_zeile(&format!("/// {MARKE}\nx")), Some(1));
        assert_eq!(marke_zeile(&format!("//! {MARKE}\nx")), Some(1));
        // a shebang line, then the marking
        assert_eq!(
            marke_zeile(&format!("#!/usr/bin/env python3\n# {MARKE}\nx = 1\n")),
            Some(2)
        );
        // front matter, the marking in line 4
        assert_eq!(
            marke_zeile(&format!("---\ntitel: a\n---\n<!-- {MARKE} -->\n# A\n")),
            Some(4)
        );
    }

    #[test]
    fn nfc_und_crlf() {
        // the marking written with the umlaut as two code points
        let nfd = "Entwurf, KI-unterstu\u{308}tzt";
        assert_ne!(nfd, MARKE);
        assert_eq!(marke_zeile(nfd), Some(1));
        assert_eq!(marke_zeile(&format!("# {nfd}\n")), Some(1));
        assert_eq!(marke_zeile(&format!("x\n// {nfd} */\n")), Some(2));
        assert_eq!(marke_zeile("Entwurf, KI-unterstu\u{308}tzt\r\nx"), Some(1));
        // the plain `u` is another text
        assert_eq!(marke_zeile("Entwurf, KI-unterstutzt\n"), None);
        assert!(
            unicode_normalization::UnicodeNormalization::nfc(MARKE).eq(MARKE.chars()),
            "the constant is in NFC"
        );
        // CRLF counts as LF, in every line
        assert_eq!(
            marke_zeile(&format!("a\r\nb\r\n# {MARKE}\r\nc\r\n")),
            Some(3)
        );
        assert_eq!(marke_zeile(&format!("# {MARKE} -->\r\n")), Some(1));
        assert_eq!(marke_zeile(&format!("{MARKE}\r")), Some(1));
    }

    #[test]
    fn die_marke_mitten_im_satz_zaehlt_nicht() {
        for t in [
            "siehe Entwurf, KI-unterstützt hier\n",
            "# siehe Entwurf, KI-unterstützt\n",
            "Das ist ein Entwurf, KI-unterstützt\n",
            "Entwurf, KI-unterstützt hier\n",
            "x\ny\nsiehe Entwurf, KI-unterstützt hier\n",
            "- Entwurf, KI-unterstützt\n",
            "1. Entwurf, KI-unterstützt\n",
            "\"Entwurf, KI-unterstützt\"\n",
        ] {
            assert_eq!(marke_zeile(t), None, "{t:?}");
        }
    }

    #[test]
    fn markiere_und_marke_zeile_passen_zusammen() {
        for t in ["", "Ergebnis.\n", "# Titel\n\ntext\n"] {
            let m = markiere(true, false, t);
            assert_eq!(marke_zeile(&m), Some(1), "{m:?}");
            assert_eq!(marke_zeile(&markiere(true, true, &m)), None, "{t:?}");
        }
    }

    #[test]
    fn abnahme_nur_durch_einen_menschen() {
        let ps = "ps_00000000000000000000000000000e01";
        let hash = "a".repeat(64);
        let z = abnehmen(Aufrufer::Mensch, Some(ps), &hash).expect("accepted");
        assert_eq!(z.len(), 5);
        assert_eq!(z["aktionsname"], "entwurf.abgenommen");
        assert_eq!(z["ergebnis"], "abgenommen");
        assert_eq!(z["fassung"], 2);
        assert_eq!(z["handelnd"], ps);
        assert_eq!(z["inhalt"], hash.as_str());
        assert_eq!(
            abnehmen(Aufrufer::Agent, None, &hash),
            Err(Code::AbnahmeAgent)
        );
        assert_eq!(
            abnehmen(Aufrufer::Agent, Some(ps), &hash),
            Err(Code::AbnahmeAgent)
        );
        assert_eq!(
            abnehmen(Aufrufer::Unbekannt, Some(ps), &hash),
            Err(Code::AbnahmeAgent)
        );
        assert_eq!(
            abnehmen(Aufrufer::Mensch, None, &hash),
            Err(Code::AbnahmeAgent)
        );
        for ps in [
            "ps_0",
            "00000000000000000000000000000e01",
            "ps_0000000000000000000000000000E01x",
            "ps_g0000000000000000000000000000e01",
            "ps_00000000000000000000000000000e011",
        ] {
            assert_eq!(
                abnehmen(Aufrufer::Mensch, Some(ps), &hash),
                Err(Code::Eingabe),
                "{ps}"
            );
        }
        for h in [
            "",
            "a",
            "A".repeat(64).as_str(),
            "a".repeat(40).as_str(),
            "a".repeat(65).as_str(),
        ] {
            assert_eq!(
                abnehmen(Aufrufer::Mensch, Some(ps), h),
                Err(Code::Eingabe),
                "{h}"
            );
        }
    }
}
