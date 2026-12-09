//! Identity and trailers of a commit (stage 18, contract section 9.7). Both checks are off with an empty list. They apply to every
//! commit of the push, a merge commit like any other. No finding holds a name, an address, a pattern or a trailer name.

use crate::code::Code;
use crate::eingabe::{Commit, Identitaet};
use crate::fund::{Art, Fund};
use crate::optionen::IdentitaetMuster;

/// True when `text` is the whole of `muster`, where `*` stands for any number of bytes (also none) and every other byte for itself.
/// The work is `text.len() * muster.len()` steps, with no going back: the set of places in the pattern that the text read so far
/// can have reached is carried from byte to byte.
fn passt(muster: &[u8], text: &[u8]) -> bool {
    let mut aktiv = vec![false; muster.len() + 1];
    aktiv[0] = true;
    nach_sternen(muster, &mut aktiv);
    for byte in text {
        let mut neu = vec![false; muster.len() + 1];
        for (stelle, zeichen) in muster.iter().enumerate() {
            if !aktiv[stelle] {
                continue;
            }
            if *zeichen == b'*' {
                neu[stelle] = true;
            } else if zeichen == byte {
                neu[stelle + 1] = true;
            }
        }
        nach_sternen(muster, &mut neu);
        aktiv = neu;
    }
    aktiv[muster.len()]
}

/// A `*` that is reached also lets the pattern go on after it without reading a byte.
fn nach_sternen(muster: &[u8], aktiv: &mut [bool]) {
    for (stelle, zeichen) in muster.iter().enumerate() {
        if *zeichen == b'*' && aktiv[stelle] {
            aktiv[stelle + 1] = true;
        }
    }
}

/// True when an entry allows the identity: the name byte for byte, the address without ASCII case, both for the same entry.
fn erlaubt(liste: &[IdentitaetMuster], i: &Identitaet) -> bool {
    let mail = i.mail.to_ascii_lowercase();
    liste.iter().any(|e| {
        passt(e.name.as_bytes(), i.name.as_bytes())
            && passt(e.mail.to_ascii_lowercase().as_bytes(), mail.as_bytes())
    })
}

fn ist_leer(zeile: &str) -> bool {
    zeile.bytes().all(|b| b == b' ' || b == b'\t')
}

/// The lines of the trailer block of a message, with their numbers from 1: the last paragraph, blank lines at the end not counted.
fn block(nachricht: &str) -> Vec<(usize, &str)> {
    let zeilen: Vec<&str> = nachricht
        .split('\n')
        .map(|z| z.strip_suffix('\r').unwrap_or(z))
        .collect();
    let Some(ende) = zeilen.iter().rposition(|z| !ist_leer(z)) else {
        return Vec::new();
    };
    let anfang = zeilen[..ende]
        .iter()
        .rposition(|z| ist_leer(z))
        .map_or(0, |p| p + 1);
    (anfang..=ende).map(|i| (i + 1, zeilen[i])).collect()
}

/// The name of a trailer line: letters, digits and hyphens at the start (after blanks and tabs), then blanks and tabs and a colon.
fn trailer_name(zeile: &str) -> Option<&str> {
    let rest = zeile.trim_start_matches([' ', '\t']);
    let laenge = rest
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-')
        .count();
    let (name, danach) = rest.split_at(laenge);
    (!name.is_empty() && danach.trim_start_matches([' ', '\t']).starts_with(':')).then_some(name)
}

/// Stage 18: all identity findings first (author before committer for each commit), then all trailer findings. The trailer
/// list is the sorted one; `eintrag` is the index in it from 1.
pub(crate) fn funde(
    identitaeten: &[IdentitaetMuster],
    trailer: &[String],
    commits: &[Commit],
) -> Vec<Fund> {
    let mut aus = Vec::new();
    if !identitaeten.is_empty() {
        for (c, commit) in commits.iter().enumerate() {
            if !erlaubt(identitaeten, &commit.autor) {
                aus.push(Fund::in_commit(Code::Identitaet, c, None, Art::Autor, None));
            }
            if !erlaubt(identitaeten, &commit.committer) {
                aus.push(Fund::in_commit(
                    Code::Identitaet,
                    c,
                    None,
                    Art::Committer,
                    None,
                ));
            }
        }
    }
    if !trailer.is_empty() {
        for (c, commit) in commits.iter().enumerate() {
            for (n, zeile) in block(&commit.nachricht) {
                let Some(name) = trailer_name(zeile) else {
                    continue;
                };
                if let Some(k) = trailer.iter().position(|t| t.eq_ignore_ascii_case(name)) {
                    aus.push(Fund::in_commit(
                        Code::Trailer,
                        c,
                        Some(n),
                        Art::Trailer,
                        Some(k + 1),
                    ));
                }
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn muster(name: &str, mail: &str) -> IdentitaetMuster {
        IdentitaetMuster {
            name: name.to_owned(),
            mail: mail.to_owned(),
        }
    }

    fn id(name: &str, mail: &str) -> Identitaet {
        Identitaet {
            name: name.to_owned(),
            mail: mail.to_owned(),
        }
    }

    fn commit(nachricht: &str, autor: Identitaet, committer: Identitaet) -> Commit {
        Commit {
            hash: "1".repeat(40),
            nachricht: nachricht.to_owned(),
            autor,
            committer,
        }
    }

    #[test]
    fn muster_mit_stern() {
        let ja = [
            ("", ""),
            ("*", ""),
            ("*", "abc"),
            ("**", "abc"),
            ("abc", "abc"),
            ("a*c", "abc"),
            ("a*c", "ac"),
            ("a*c", "abbbc"),
            ("*c", "abc"),
            ("a*", "abc"),
            ("*b*", "abc"),
            ("a*b*c", "aXbYc"),
            ("a*b*c", "abbc"),
            ("*ab", "aab"),
            ("*ab*ab", "abab"),
            ("a*a*a", "aaa"),
            ("*abc", "xabxabc"),
            ("Team *", "Team Alpha"),
            ("team.*@example.invalid", "team.alpha@example.invalid"),
            ("*@example.invalid", "x@example.invalid"),
            ("ä*", "äbc"),
            ("*ü", "aü"),
            ("a*", "a"),
            ("*", "ä"),
        ];
        for (m, t) in ja {
            assert!(passt(m.as_bytes(), t.as_bytes()), "{m:?} {t:?}");
        }
        let nein = [
            ("", "a"),
            ("a", ""),
            ("a", "b"),
            ("a", "ab"),
            ("ab", "a"),
            ("a*c", "ab"),
            ("a*c", "bc"),
            ("a*c", "abcd"),
            ("*c", "abcd"),
            ("a*", "ba"),
            ("*b*", "ac"),
            ("a*b*c", "acb"),
            ("*ab", "aba"),
            ("a*a*a", "aa"),
            ("abc", "ABC"),
            ("a.c", "abc"),
            ("a?c", "abc"),
            ("a[b]c", "abc"),
            ("Team *", "Team"),
            ("Team *", "team Alpha"),
            ("ä", "Ä"),
            ("*ab", "ab_ac"),
        ];
        for (m, t) in nein {
            assert!(!passt(m.as_bytes(), t.as_bytes()), "{m:?} {t:?}");
        }
        // A pattern of the shape that makes a naive match slow: the work stays small.
        let lang = "a".repeat(100_000);
        assert!(!passt("*a*a*a*a*a*a*b".as_bytes(), lang.as_bytes()));
        assert!(passt("*a*a*a*a*a*a".as_bytes(), lang.as_bytes()));
    }

    #[test]
    fn identitaet_name_genau_und_mail_ohne_ascii_case() {
        let liste = [
            muster("Mira Muster", "mira.muster@example.invalid"),
            muster("Team *", "team.*@example.invalid"),
        ];
        assert!(erlaubt(
            &liste,
            &id("Mira Muster", "mira.muster@example.invalid")
        ));
        assert!(erlaubt(
            &liste,
            &id("Mira Muster", "MIRA.Muster@Example.INVALID")
        ));
        assert!(erlaubt(
            &liste,
            &id("Team Alpha", "team.alpha@example.invalid")
        ));
        assert!(erlaubt(&liste, &id("Team ", "TEAM.@example.invalid")));
        assert!(!erlaubt(
            &liste,
            &id("mira muster", "mira.muster@example.invalid")
        ));
        assert!(!erlaubt(
            &liste,
            &id("Mira Muster", "team.alpha@example.invalid")
        ));
        assert!(!erlaubt(
            &liste,
            &id("Team Alpha", "mira.muster@example.invalid")
        ));
        assert!(!erlaubt(
            &liste,
            &id("Assistent Beispiel", "assistent@example.invalid")
        ));
        assert!(!erlaubt(
            &liste,
            &id("Mira Muster", "mira.muster@example.invalid.x")
        ));
        assert!(!erlaubt(
            &[],
            &id("Mira Muster", "mira.muster@example.invalid")
        ));
        // The pattern is compared without ASCII case on the address side too.
        assert!(erlaubt(
            &[muster("a", "Max@Example.ORG")],
            &id("a", "max@example.org")
        ));
        // The name is no Unicode comparison: another spelling is a foreign identity.
        assert!(!erlaubt(
            &[muster("Jose\u{301}", "*")],
            &id("Jos\u{e9}", "a@example.invalid")
        ));
        assert!(!erlaubt(&[muster("Ä", "*")], &id("ä", "a@example.invalid")));
    }

    #[test]
    fn nur_mit_nicht_leerer_liste_und_je_feld_ein_fund() {
        let mira = id("Mira Muster", "mira.muster@example.invalid");
        let fremd = id("Assistent Beispiel", "assistent@example.invalid");
        let liste = [muster("Mira Muster", "mira.muster@example.invalid")];
        let c = [
            commit("a", mira.clone(), mira.clone()),
            commit("b", fremd.clone(), mira.clone()),
            commit("c", mira.clone(), fremd.clone()),
            commit("d", fremd.clone(), fremd),
        ];
        let f = funde(&liste, &[], &c);
        let kurz: Vec<(Option<usize>, Art)> = f.iter().map(|x| (x.commit, x.art)).collect();
        assert_eq!(
            kurz,
            [
                (Some(1), Art::Autor),
                (Some(2), Art::Committer),
                (Some(3), Art::Autor),
                (Some(3), Art::Committer)
            ]
        );
        assert!(f.iter().all(|x| x.stufe == Code::Identitaet
            && x.zeile.is_none()
            && x.eintrag.is_none()
            && x.aenderung.is_none()
            && x.datei.is_none()));
        assert_eq!(funde(&[], &[], &c).len(), 0);
    }

    #[test]
    fn trailer_block_ist_der_letzte_absatz() {
        assert_eq!(block("a\n\nb\nc\n"), [(3, "b"), (4, "c")]);
        assert_eq!(block("a\nb"), [(1, "a"), (2, "b")]);
        assert_eq!(block("a\n\n\n\nb\n\n \t\n"), [(5, "b")]);
        assert_eq!(block("\n\nb"), [(3, "b")]);
        assert_eq!(block("a\r\n\r\nb\r\nc\r\n"), [(3, "b"), (4, "c")]);
        assert_eq!(block("a\n \t \nb"), [(3, "b")]);
        assert_eq!(block("x"), [(1, "x")]);
        assert_eq!(block("").len(), 0);
        assert_eq!(block("\n \n\t\n").len(), 0);
        // A line of blanks and tabs is blank; any other character makes it text.
        assert_eq!(block("a\n.\nb"), [(1, "a"), (2, "."), (3, "b")]);
    }

    #[test]
    fn trailer_zeile() {
        assert_eq!(trailer_name("Co-authored-by: x"), Some("Co-authored-by"));
        assert_eq!(
            trailer_name("  \tCo-authored-by : x"),
            Some("Co-authored-by")
        );
        assert_eq!(trailer_name("A1-b:"), Some("A1-b"));
        assert_eq!(trailer_name("a\t:x"), Some("a"));
        assert_eq!(trailer_name("Generated with Claude"), None);
        assert_eq!(trailer_name("Co authored: x"), None);
        assert_eq!(trailer_name(": x"), None);
        assert_eq!(trailer_name(""), None);
        assert_eq!(trailer_name("Name"), None);
        assert_eq!(trailer_name("Name  "), None);
        assert_eq!(trailer_name("Name_x: y"), None);
        assert_eq!(trailer_name("Näme: y"), None);
        assert_eq!(trailer_name("x:"), Some("x"));
    }

    fn c(nachricht: &str) -> Commit {
        let m = id("Mira Muster", "mira.muster@example.invalid");
        commit(nachricht, m.clone(), m)
    }

    fn t(liste: &[&str], nachricht: &str) -> Vec<(usize, usize)> {
        let l: Vec<String> = liste.iter().map(|s| (*s).to_owned()).collect();
        funde(&[], &l, &[c(nachricht)])
            .iter()
            .map(|f| (f.zeile.expect("line"), f.eintrag.expect("entry")))
            .collect()
    }

    #[test]
    fn trailer_treffer() {
        let liste = ["Co-authored-by", "Generated-by"];
        assert_eq!(
            t(&liste, "Neu\n\nCo-authored-by: x <x@example.invalid>\n"),
            [(3, 1)]
        );
        assert_eq!(t(&liste, "Neu\n\nCO-AUTHORED-BY: x"), [(3, 1)]);
        assert_eq!(t(&liste, "Neu\n\nco-authored-by: x"), [(3, 1)]);
        assert_eq!(t(&liste, "Neu\n\nGenerated-by : x"), [(3, 2)]);
        assert_eq!(t(&liste, "Neu\n\n    Co-authored-by: x"), [(3, 1)]);
        assert_eq!(t(&liste, "Co-authored-by: x"), [(1, 1)]);
        assert_eq!(t(&liste, "Neu\r\n\r\nCo-authored-by: x\r\n"), [(3, 1)]);
        assert_eq!(
            t(&liste, "Neu\n\nCo-authored-by: a\nGenerated-by: b\n"),
            [(3, 1), (4, 2)]
        );
        assert_eq!(
            t(
                &liste,
                "Neu\n\nCo-authored-by: a\nSigned-off-by: b\nGenerated-by: c\n\n\n"
            ),
            [(3, 1), (5, 2)]
        );
        // Not in the last paragraph, not a whole name, no colon, in the text.
        assert_eq!(
            t(&liste, "Neu\n\nCo-authored-by: a\n\nSigned-off-by: b").len(),
            0
        );
        assert_eq!(
            t(
                &liste,
                "Hier steht Co-authored-by: Assistent im Text.\n\nSigned-off-by: x"
            )
            .len(),
            0
        );
        assert_eq!(
            t(
                &liste,
                "Neu\n\nCo-authored-bys: a\nCo-authored-by-x: b\nGenerated: c"
            )
            .len(),
            0
        );
        assert_eq!(t(&liste, "Neu\n\nCo-authored-by a").len(), 0);
        assert_eq!(
            t(&liste, "Neu\n\nGenerated with Co-authored-by: a").len(),
            0
        );
        assert_eq!(t(&[], "Co-authored-by: x").len(), 0);
        assert_eq!(t(&liste, "").len(), 0);
        // Findings carry the stage and the commit, never a name.
        let l = vec!["Co-authored-by".to_owned()];
        let f = funde(&[], &l, &[c("ok"), c("Neu\n\nCo-authored-by: x")]);
        assert_eq!(f.len(), 1);
        assert_eq!(
            (
                f[0].stufe,
                f[0].art,
                f[0].commit,
                f[0].aenderung,
                f[0].datei.clone()
            ),
            (Code::Trailer, Art::Trailer, Some(1), None, None)
        );
    }

    #[test]
    fn die_funde_der_identitaet_stehen_vor_denen_der_trailer() {
        let fremd = id("Assistent Beispiel", "assistent@example.invalid");
        let ids = [muster("Mira Muster", "mira.muster@example.invalid")];
        let tr = vec!["Co-authored-by".to_owned()];
        let cs = [
            commit("Neu\n\nCo-authored-by: a", fremd.clone(), fremd),
            c("Neu\n\nCo-authored-by: b"),
        ];
        let f = funde(&ids, &tr, &cs);
        let kurz: Vec<(Code, Option<usize>)> = f.iter().map(|x| (x.stufe, x.commit)).collect();
        assert_eq!(
            kurz,
            [
                (Code::Identitaet, Some(0)),
                (Code::Identitaet, Some(0)),
                (Code::Trailer, Some(0)),
                (Code::Trailer, Some(1))
            ]
        );
    }
}
