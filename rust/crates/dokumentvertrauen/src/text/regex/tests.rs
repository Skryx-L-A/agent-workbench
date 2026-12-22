use super::*;

fn spannen(muster: &str, flags: Flags, text: &str) -> Vec<(usize, usize)> {
    let z = zeichen(text);
    Regex::mit_flags(muster, flags)
        .unwrap()
        .alle(&z)
        .iter()
        .map(|t| (t.start(), t.ende()))
        .collect()
}

#[test]
fn lookaround_und_wortgrenzen_wie_python() {
    let f = Flags::KEINE;
    assert_eq!(spannen(r"\d+", f, "ab 12 345 x"), [(3, 5), (6, 9)]);
    assert_eq!(
        spannen(r"(?<=[.!?])\s+", f, "Ein Satz. Noch einer!  Und?\nEnde"),
        [(9, 10), (21, 23), (27, 28)]
    );
    assert_eq!(
        spannen(
            r"(?<![\w.,])\d+(?:[.,]\d+)*(?![\w])",
            f,
            "a1 12,5 x3.4 7. 1.2.3 INC0012 (42)"
        ),
        [(3, 7), (13, 14), (16, 21), (31, 33)]
    );
    assert_eq!(
        spannen(r"(?<=\S)[ ]{2,}(?=\S)", f, "a  b   c d  "),
        [(1, 3), (4, 7)]
    );
    assert!(spannen(r"\b", f, "").is_empty());
}

#[test]
fn ignorecase_kennt_die_sonderfaelle_von_python() {
    assert_eq!(
        spannen(
            r"\b(?:nicht|kein(?:e[nmrs]?)?|nie)\b|n't\b",
            Flags::I,
            "Nicht KEINEN nie niemals don't Nie"
        ),
        [(0, 5), (6, 12), (13, 16), (27, 30), (31, 34)]
    );
    assert_eq!(spannen("i+", Flags::I, "İıIi"), [(0, 4)]);
    assert_eq!(
        spannen(
            r"(\d+(?:[.,]\d+)?)\s*(prozent|%|tage?)(?![^\W\d_])",
            Flags::I,
            "5 Prozent 3,5%x 10 TAGE 7tag1"
        ),
        [(0, 9), (16, 23), (24, 28)]
    );
}

#[test]
fn anker_dotall_und_genuegsame_wiederholung() {
    assert_eq!(
        spannen(r"```.*?(?:```|\Z)", Flags::S, "a ```x\ny``` b ```offen"),
        [(2, 11), (14, 22)]
    );
    assert_eq!(
        spannen(
            r"(?m)[a-zäöüß]{2,}-[ \t]*\n[ \t]*[a-zäöüß]",
            Flags::KEINE,
            "Wort-\n teil und ab-\nX"
        ),
        [(1, 8)]
    );
    assert_eq!(
        spannen(r"^\|[\s:|-]+\|?$", Flags::KEINE, "|---|:--|\n"),
        [(0, 10)]
    );
    assert_eq!(spannen("$", Flags::KEINE, "ab\n"), [(2, 2), (3, 3)]);
    assert_eq!(
        spannen("(?m)$", Flags::KEINE, "ab\ncd\n"),
        [(2, 2), (5, 5), (6, 6)]
    );
    assert_eq!(spannen("a{2,3}?", Flags::KEINE, "aaaaa"), [(0, 2), (2, 4)]);
}

#[test]
fn leere_treffer_rutschen_vor_wie_ab_python_3_7() {
    assert_eq!(
        spannen("x*", Flags::KEINE, "abxd"),
        [(0, 0), (1, 1), (2, 3), (3, 3), (4, 4)]
    );
    let z = zeichen("abxd");
    assert_eq!(Regex::neu("x*").unwrap().ersetze(&z, "-"), "-a-b--d-");
}

#[test]
fn alternativen_und_gruppen_nehmen_die_erste_erfolgreiche_reihenfolge() {
    let z = zeichen("abcd");
    let t = Regex::neu("(a|ab)(c|bcd)(d*)").unwrap().suche(&z).unwrap();
    assert_eq!(
        (t.gruppe(1), t.gruppe(2), t.gruppe(3)),
        (Some((0, 1)), Some((1, 4)), Some((4, 4)))
    );
    assert_eq!(t.letzte, Some(3));
}

#[test]
fn nicht_unterstuetztes_wird_abgelehnt() {
    for muster in [
        r"(a)\1",
        r"(?P<x>a)",
        r"(?<=a+)b",
        r"a**",
        "a++",
        "[b-a]",
        "(a",
    ] {
        assert!(Regex::neu(muster).is_err(), "{muster}");
    }
}

#[test]
fn teilen_und_ganz() {
    let z = zeichen("Ein Satz. Noch einer!  Und?");
    let satz = Regex::neu(r"(?<=[.!?])\s+").unwrap();
    assert_eq!(satz.teile(&z), ["Ein Satz.", "Noch einer!", "Und?"]);
    let sha = Regex::neu(r"[0-9a-f]{64}\Z").unwrap();
    assert!(sha.ganz(&zeichen(&"a".repeat(64))).is_some());
    assert!(sha.ganz(&zeichen(&"a".repeat(63))).is_none());
}
