//! Questions and remarks to a person (A83, contract section 9.6), stage 15. A line hits when one of four rules holds. Only content
//! that is UTF-8 and commit messages are checked. One finding per hit line.

use std::collections::BTreeSet;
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

/// The names after `@` that are no address to a person: the documentation tags of the contract, the at-rules of CSS, the
/// documentation tags of JavaScript and the common decorators of one word (contract 9.6, rule 1). A closed list: every entry
/// stands on its own in the contract, there is no pattern behind it.
const DOKU_MARKEN: [&str; 40] = [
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
    // The at-rules of CSS.
    "import",
    "keyframes",
    "font-face",
    "media",
    "charset",
    "namespace",
    "supports",
    "page",
    "layer",
    "property",
    // The documentation tags of JavaScript.
    "class",
    "requires",
    "author",
    "license",
    "module",
    "constructor",
    "extends",
    "private",
    "public",
    "static",
    // The common decorators of one word.
    "staticmethod",
    "classmethod",
    "wraps",
    "task",
    "display",
    "setup",
];

/// Rule 2: a marker at the start of the line, after blanks and one comment sign.
static MARKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \t]*(?:(?:<!--|/\*+|//[/!]?|--|#+|;+|\*)[ \t]*)?(?:FRAGE:|ANMERKUNG:|QUESTION:|NOTE TO |(?:TODO|FIXME)\(([^)\s][^)\s]*))")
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

/// A line that is only a decorator: after blanks `@name` or `@name(...)` and nothing else (contract 9.6, rule 1, the exception of the
/// file).
static DEKORATORZEILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^@([a-z0-9][a-z0-9_-]*)(?:\(.*\))?$").expect("a fixed pattern compiles")
});

/// The files in which a decorator line switches rule 1 off for its name: the endings of the languages with decorators or
/// annotations, in lower case. Never a text file and never a commit message.
const DEKORATOR_ENDUNGEN: [&str; 7] = [".py", ".java", ".kt", ".ts", ".tsx", ".js", ".jsx"];

/// The names that stand alone in a decorator line of `text`.
fn dekoratoren(text: &str) -> BTreeSet<String> {
    zeilen(text)
        .filter_map(|(_, z)| {
            let z = z
                .trim_start_matches([' ', '\t'])
                .trim_end_matches(['\r', ' ', '\t']);
            DEKORATORZEILE.captures(z).map(|c| c[1].to_owned())
        })
        .collect()
}

/// True when the text before an `@` makes it a citation key of Pandoc: directly after `[`, or after `; ` while a square bracket
/// is open (more `[` than `]` up to there; contract 9.6, rule 1).
fn zitierschluessel(vorher: &str) -> bool {
    vorher.ends_with('[')
        || (vorher.ends_with("; ") && vorher.matches('[').count() > vorher.matches(']').count())
}

/// Rule 1: an address `@name word` that is no tag, no citation key and no decorator of the file (`dekoratoren`).
fn anrede(zeile: &str, dekoratoren: &BTreeSet<String>) -> bool {
    ANREDE.captures_iter(zeile).any(|c| {
        let Some(name) = c.get(1) else {
            return false;
        };
        let vorher = &zeile[..name.start().saturating_sub(1)];
        !DOKU_MARKEN.contains(&name.as_str())
            && !dekoratoren.contains(name.as_str())
            && !zitierschluessel(vorher)
    })
}

/// Rule 2: a marker at the start of the line. `TODO(` and `FIXME(` do not hit when the first word in the brackets is a name of
/// capitals, digits and `_` with at least two capitals (a version or a tag such as `MSRV`, no person).
fn marke(zeile: &str) -> bool {
    let Some(c) = MARKE.captures(zeile) else {
        return false;
    };
    c.get(1).is_none_or(|w| {
        let w = w.as_str();
        let grossname = w
            .chars()
            .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '_')
            && w.chars().filter(char::is_ascii_uppercase).count() >= 2;
        !grossname
    })
}

fn trifft(zeile: &str, dekoratoren: &BTreeSet<String>) -> bool {
    anrede(zeile, dekoratoren)
        || marke(zeile)
        || (zeile.trim_end().ends_with('?') && DU.is_match(zeile))
        || BITTE.is_match(zeile)
}

/// True when the line is a question or a remark to a person; the exception of the file (decorator lines) is not applied.
#[must_use]
pub fn zeile_trifft(zeile: &str) -> bool {
    trifft(zeile, &BTreeSet::new())
}

/// True when the path ends in one of [`DEKORATOR_ENDUNGEN`].
fn dekorator_datei(pfad: &str) -> bool {
    let klein = pfad.to_ascii_lowercase();
    DEKORATOR_ENDUNGEN.iter().any(|e| klein.ends_with(e))
}

/// Stage 15 over the changes and the commit messages.
pub(crate) fn funde(dateien: &[(usize, &Datei)], commits: &[Commit]) -> Vec<Fund> {
    let mut aus = Vec::new();
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        // UTF-8, or UTF-16 with a byte order mark (contract 9.5, G2).
        let Some(text) = d.inhalt.as_deref().and_then(als_text) else {
            continue;
        };
        let deko = if dekorator_datei(&d.pfad) {
            dekoratoren(&text)
        } else {
            BTreeSet::new()
        };
        for (n, zeile) in zeilen(&text) {
            if trifft(zeile, &deko) {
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

    #[test]
    fn die_geschlossene_liste_der_namen() {
        for name in DOKU_MARKEN {
            let z = format!("@{name} etwas");
            assert!(!zeile_trifft(&z), "{z}");
        }
        for z in [
            "@import url(\"a.css\");",
            "@keyframes smoke {",
            " * @class MyModule",
            "# @staticmethod before @classmethod",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
        // Not on the list: a name with `_`, a name of two words, a name that only starts like an entry.
        for z in [
            "@max_muster bitte pruefen",
            "@max_muster das sieht gut aus",
            "# @max_muster warum dauert das so lange?",
            "@login_required etwas",
            "@override_settings etwas",
            "@imports etwas",
            "@class2 etwas",
            "@font etwas",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
    }

    #[test]
    fn zitierschluessel_in_eckigen_klammern() {
        for z in [
            "Der Verlauf [@he_etal2020 p. 3] passt.",
            "Der Verlauf [@a2020; @he_etal2020 p. 3] passt.",
            "[@he_etal2020 und mehr",
            "([@he_etal2020 p. 3])",
            "[x; @he_etal2020 p. 3]",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
        for z in [
            "Der Verlauf @he_etal2020 zeigt das.",
            "Der Verlauf [ @he_etal2020 p. 3] passt.",
            "Der Verlauf x; @he_etal2020 p. 3 passt.",
            "[a] ; @he_etal2020 p. 3",
            "[a]; @he_etal2020 p. 3",
            "[@a2020] und @anna bitte",
            "[a;@anna bitte",
            "[see @anna bitte",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
        // The known limit: after `; ` inside an open bracket every name counts as a key, an address included.
        assert!(!zeile_trifft("[@a2020; @anna bitte"));
        // The brackets count, not the last one (contract 9.6): one `[` and one `]` close, two `[` and one `]` stay open.
        assert!(zeile_trifft("x] [y; @anna schau mal"));
        assert!(!zeile_trifft("[[a]; @he_etal2020 p. 3"));
    }

    #[test]
    fn marken_mit_grossnamen_in_der_klammer() {
        for z in [
            "// TODO(MSRV 1.87): switch to the new method",
            "// TODO(MSRV future): drop this",
            "TODO(MSRV)",
            "TODO(HACK) x",
            "FIXME(MS1) x",
            "# TODO(MAX_2) x",
            "TODO(MSRV",
        ] {
            assert!(!zeile_trifft(z), "{z}");
        }
        for z in [
            "TODO(max) x",
            "TODO(Max) x",
            "TODO(A) x",
            "TODO(1.87) x",
            "TODO(MSRVx) x",
            "TODO(mSRV) x",
            "FIXME(max): x",
            "// TODO(taiki-e): x",
            "TODO(anna) x",
            "TODO(a",
        ] {
            assert!(zeile_trifft(z), "{z}");
        }
    }

    #[test]
    fn die_dekoratorzeile_einer_datei() {
        let text = "@override_settings(DEBUG=True)\n  @method_decorator\n\t@wrapped   \r\n@a b\n# @ignored\n";
        let namen = dekoratoren(text);
        let soll: BTreeSet<String> = ["override_settings", "method_decorator", "wrapped"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(namen, soll);
        assert!(dekoratoren("@Upper\n@x(a)b\n").is_empty());
        for pfad in [
            "a.py", "a.java", "a.kt", "a.ts", "a.tsx", "a.js", "a.jsx", "src/A.PY", "x/A.Java",
        ] {
            assert!(dekorator_datei(pfad), "{pfad}");
        }
        for pfad in [
            "a.md", "a.txt", "a.rst", "a.pyc", "py", "a.json", "a.kts", "a.css",
        ] {
            assert!(!dekorator_datei(pfad), "{pfad}");
        }
    }

    #[test]
    fn die_ausnahme_der_datei_gilt_nur_im_selben_text() {
        let mit = b"@override_settings(DEBUG=True)\ndef t():\n    # @override_settings does not work here\n    # @max_muster das sieht gut aus\n";
        let ohne = b"def t():\n    # @override_settings does not work here\n    # @max_muster das sieht gut aus\n";
        let treffer = |pfad: &str, inhalt: &[u8]| -> Vec<usize> {
            let d = [datei(pfad, inhalt, DateiArt::Neu)];
            let idx: Vec<(usize, &Datei)> = d.iter().enumerate().collect();
            funde(&idx, &[]).iter().filter_map(|f| f.zeile).collect()
        };
        // The name of a decorator line is free in the file; another name is not.
        assert_eq!(treffer("a.py", mit), [4]);
        assert_eq!(treffer("a.PY", mit), [4]);
        assert_eq!(treffer("a.tsx", mit), [4]);
        // No decorator line in the file: both hit.
        assert_eq!(treffer("a.py", ohne), [2, 3]);
        // A text file never gets the exception, and neither does a commit message.
        assert_eq!(treffer("a.md", mit), [3, 4]);
        assert_eq!(treffer("a.txt", mit), [3, 4]);
        let c = [commit(
            "@override_settings(DEBUG=True)\n@override_settings is used\n",
        )];
        assert_eq!(funde(&[], &c).len(), 1);
        // One more file does not borrow from another.
        let d = [
            datei("a.py", b"@wraps\n", DateiArt::Neu),
            datei(
                "b.py",
                b"# @wraps_it etwas\n# @override_settings etwas\n",
                DateiArt::Neu,
            ),
        ];
        let idx: Vec<(usize, &Datei)> = d.iter().enumerate().collect();
        assert_eq!(funde(&idx, &[]).len(), 2);
    }

    #[test]
    fn die_erwaehnung_in_einer_commit_nachricht_trifft_gewollt() {
        for m in [
            "Thanks to @jonhoo for catching this one.",
            "Fixed #1 -- Made @non_atomic_requests recognize async views.",
            "As requested by @carllerche in the review",
        ] {
            assert!(zeile_trifft(m), "{m}");
            assert_eq!(funde(&[], &[commit(m)]).len(), 1, "{m}");
        }
    }
}
