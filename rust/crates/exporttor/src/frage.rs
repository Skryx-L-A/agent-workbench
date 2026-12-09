//! Questions and remarks to a person (A83, contract section 9.6), stage 15. A line hits when one of four rules holds. Only content
//! that is UTF-8 and commit messages are checked. One finding per hit line.

use std::sync::LazyLock;

use regex::Regex;

use crate::code::Code;
use crate::eingabe::{Commit, Datei, DateiArt};
use crate::fund::{Art, Fund};
use crate::text::{als_text, zeilen};

/// Rule 1: `@` at the start of a word, a name in lower case, one blank and one more word.
static ANREDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\p{L}\p{N}_])@([a-z0-9][a-z0-9_-]*) [\p{L}\p{N}_]")
        .expect("a fixed pattern compiles")
});

/// The documentation tags that are no address to a person.
const DOKU_MARKEN: [&str; 14] = [
    "param",
    "return",
    "returns",
    "throws",
    "throw",
    "see",
    "since",
    "type",
    "typedef",
    "example",
    "deprecated",
    "link",
    "inheritdoc",
    "override",
];

/// Rule 2: a marker at the start of the line, after blanks and one comment sign.
static MARKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \t]*(?:(?:<!--|/\*+|//[/!]?|--|#+|;+|\*)[ \t]*)?(?:FRAGE:|ANMERKUNG:|QUESTION:|NOTE TO |(?:TODO|FIXME)\([^)\s])")
        .expect("a fixed pattern compiles")
});

/// Rule 3, the second half: a word that addresses a person.
static DU: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[^\p{L}\p{N}_])(?:du|dich|dir|dein|deine|deinen|deinem|deiner|euch|euer|kannst|könntest|koenntest|could you|can you|would you|will you)(?:$|[^\p{L}\p{N}_])",
    )
    .expect("a fixed pattern compiles")
});

/// Rule 4: a request to check, confirm or clarify.
static BITTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)bitte prüfen|bitte pruefen|bitte klären|bitte klaeren|bitte bestätigen|please check|please confirm|please clarify|rückfrage|klärungsfrage",
    )
    .expect("a fixed pattern compiles")
});

/// True when the line is a question or a remark to a person.
#[must_use]
pub fn zeile_trifft(zeile: &str) -> bool {
    let anrede = ANREDE
        .captures_iter(zeile)
        .any(|c| !DOKU_MARKEN.contains(&&c[1]));
    anrede
        || MARKE.is_match(zeile)
        || (zeile.trim_end().ends_with('?') && DU.is_match(zeile))
        || BITTE.is_match(zeile)
}

/// Stage 15 over the changes and the commit messages.
pub(crate) fn funde(dateien: &[(usize, &Datei)], commits: &[Commit]) -> Vec<Fund> {
    let mut aus = Vec::new();
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        // UTF-8, or UTF-16 with a byte order mark (contract 9.5, G2).
        let Some(text) = d.inhalt.as_deref().and_then(als_text) else {
            continue;
        };
        for (n, zeile) in zeilen(&text) {
            if zeile_trifft(zeile) {
                aus.push(Fund::in_aenderung(
                    Code::FrageAnPerson,
                    *i,
                    &d.pfad,
                    Some(n),
                    Art::Frage,
                    None,
                ));
            }
        }
    }
    for (c, commit) in commits.iter().enumerate() {
        for (n, zeile) in zeilen(&commit.nachricht) {
            if zeile_trifft(zeile) {
                aus.push(Fund::in_commit(
                    Code::FrageAnPerson,
                    c,
                    Some(n),
                    Art::Frage,
                    None,
                ));
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eingabe::Identitaet;

    const FRAGEN: [&str; 10] = [
        "@beispiel kannst du das bitte gegenlesen",
        "FRAGE: Soll der Zeitraum auf 30 Tage steigen",
        "// ANMERKUNG: hier fehlt noch der Fall ohne Netz",
        "# TODO(beispiel): Grenzwert abstimmen",
        "Kannst du pruefen, ob der Wert stimmt?",
        "Hast du die alte Fassung noch?",
        "Could you confirm the limit?",
        "Bitte klären, wer den Server betreibt.",
        "Please check the retry count with the team.",
        "QUESTION: is the cache still needed",
    ];
    const NORMAL: [&str; 10] = [
        "Wie startet man das Programm? Mit dem Befehl start.",
        "Warum braucht der Dienst einen eigenen Socket?",
        "TODO: Fehlertext vereinheitlichen",
        "Siehe Abschnitt 3 fuer Details.",
        "Die Funktion liefert None, wenn der Pfad fehlt.",
        "Was passiert bei einem Abbruch? Der Lauf endet mit Exit 2.",
        "Note: the value is in milliseconds.",
        "@Override",
        "Is the port free? The check uses bind().",
        " * @param pfad Pfad der Datei",
    ];

    #[test]
    fn der_testsatz_hat_zehn_von_zehn_und_keinen_normalen() {
        for z in FRAGEN {
            assert!(zeile_trifft(z), "{z}");
        }
        for z in NORMAL {
            assert!(!zeile_trifft(z), "{z}");
        }
    }

    #[test]
    fn regel_1_anrede() {
        for z in [
            "@anna kannst",
            "x @anna bitte",
            "(@anna bitte)",
            "@a-b_c1 x",
            "@0 1",
            "  @anna x",
            "@anna ä",
            "@anna _x",
            "@anna 1",
            "@see @bob x",
            "@param a @carol b",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
        for z in [
            "@anna",
            "@anna ",
            "@anna  x",
            "@anna, x",
            "@Anna x",
            "@ anna x",
            "a@anna x",
            "mira.muster@example.invalid x",
            "_@anna x",
            "1@anna x",
            "ä@anna x",
            "@anna @x",
            "@-anna x",
            "@_anna x",
            "@param x",
            "@return x",
            "@returns x",
            "@throws x",
            "@throw x",
            "@see x",
            "@since x",
            "@type x",
            "@typedef x",
            "@example x",
            "@deprecated x",
            "@link x",
            "@inheritdoc x",
            "@override x",
            "@anna.x y",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
        // An exempt tag does not hide a second address in the same line.
        assert!(zeile_trifft("@param x und @anna bitte"));
        assert!(!zeile_trifft("@param x und @see y"));
    }

    #[test]
    fn regel_2_marken() {
        for z in [
            "FRAGE: x",
            "ANMERKUNG: x",
            "QUESTION: x",
            "NOTE TO reviewer",
            "TODO(anna) x",
            "FIXME(anna): x",
            "TODO(a",
            "  FRAGE: x",
            "\tFRAGE: x",
            "// FRAGE: x",
            "//FRAGE: x",
            "/// FRAGE: x",
            "//! FRAGE: x",
            "# FRAGE: x",
            "## FRAGE: x",
            "-- FRAGE: x",
            "; FRAGE: x",
            "* FRAGE: x",
            " * FRAGE: x",
            "/* FRAGE: x",
            "/** FRAGE: x",
            "<!-- FRAGE: x",
            "  //   NOTE TO a",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
        for z in [
            "TODO: x",
            "TODO() x",
            "TODO( ) x",
            "TODO (anna)",
            "todo(anna)",
            "frage: x",
            "Frage: x",
            "NOTE TOO",
            "NOTE: x",
            "NOTE to x",
            "x FRAGE: y",
            "let a = 1; // FRAGE: x",
            "FRAGEN: x",
            "xFRAGE: x",
            "/ FRAGE: x",
            "FIXME x",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
    }

    #[test]
    fn regel_3_fragezeichen_und_anrede() {
        for z in [
            "Kannst du das?",
            "und du?",
            "Dich fragt das?",
            "Ist das dir klar?",
            "Ist das dein Plan?",
            "deine Meinung?",
            "Ist das deinen Plan?",
            "deinem Plan?",
            "deiner Meinung?",
            "Wollt ihr euch?",
            "Ist das euer Plan?",
            "Du?",
            "KÖNNTEST gern?",
            "Koenntest du?",
            "could you?",
            "Can you?",
            "Would you?",
            "Will you?",
            "x, kannst?",
            "Kannst du das?  ",
            "Kannst du das?\r",
            "(du)?",
            "Das, du?",
            "deinen?",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
        for z in [
            "Kannst du das.",
            "Kannst du das? Ja.",
            "Das ist klar?",
            "Der Dienst ist durch?",
            "Dudelsack?",
            "duo?",
            "Dirk?",
            "Wie ist dein?x",
            "?du",
            "meine?",
            "Hier euerer?",
            "could  you?",
            "couldyou?",
            "cannot you?",
            "you?",
            "du kannst",
            "Muss du_ sein?",
            "Ist 2du so?",
            "",
            "?",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
    }

    #[test]
    fn regel_4_bitte_und_rueckfrage() {
        for z in [
            "Bitte prüfen",
            "bitte pruefen",
            "BITTE KLÄREN",
            "bitte klaeren",
            "Bitte bestätigen Sie",
            "Please check this",
            "please CONFIRM",
            "Please clarify",
            "Rückfrage an den Kunden",
            "eine Klärungsfrage",
            "xRückfrage",
            "bitte prüfen.",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
        for z in [
            "Bitte beachten",
            "bitte  prüfen",
            "pleasecheck",
            "Rueckfrage",
            "bitte bestaetigen",
            "Frage",
            "prüfen bitte",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
        assert!(zeile_trifft("please check"));
    }

    fn datei(pfad: &str, inhalt: &[u8], art: DateiArt) -> Datei {
        Datei {
            pfad: pfad.to_owned(),
            art,
            inhalt: Some(inhalt.to_vec()),
        }
    }

    fn commit(nachricht: &str) -> Commit {
        let i = Identitaet {
            name: "a".to_owned(),
            mail: "a@example.invalid".to_owned(),
        };
        Commit {
            hash: "1".repeat(40),
            nachricht: nachricht.to_owned(),
            autor: i.clone(),
            committer: i,
        }
    }

    #[test]
    fn funde_in_dateien_und_commits() {
        let d = [
            datei(
                "src/a.rs",
                b"fn a() {}\n// ANMERKUNG: Grenzwert klaeren\n",
                DateiArt::Neu,
            ),
            datei(
                "docs/ok.md",
                "Wie startet man das Programm? Mit dem Befehl start.\n".as_bytes(),
                DateiArt::Geaendert,
            ),
            datei("b.bin", b"\xff FRAGE: x", DateiArt::Neu),
            datei("c.md", b"FRAGE: x\nFRAGE: y\n", DateiArt::Geloescht),
            Datei {
                pfad: "d.md".to_owned(),
                art: DateiArt::Neu,
                inhalt: None,
            },
        ];
        let idx: Vec<(usize, &Datei)> = d.iter().enumerate().map(|(i, x)| (i + 5, x)).collect();
        let c = [
            commit("ok"),
            commit("@beispiel kannst du das gegenlesen\nzwei\nFRAGE: z"),
        ];
        let f = funde(&idx, &c);
        assert_eq!(f.len(), 3);
        assert_eq!(
            (f[0].aenderung, f[0].zeile, f[0].datei.as_deref()),
            (Some(5), Some(2), Some("src/a.rs"))
        );
        assert_eq!(
            (f[1].commit, f[1].zeile, f[1].datei.clone()),
            (Some(1), Some(1), None)
        );
        assert_eq!((f[2].commit, f[2].zeile), (Some(1), Some(3)));
        assert!(
            f.iter().all(|x| x.stufe == Code::FrageAnPerson
                && x.art == Art::Frage
                && x.eintrag.is_none())
        );
    }
}
