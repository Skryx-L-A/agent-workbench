//! The block list (A81, contract section 9.4), stage 12: an entry hits when its value stands in the text after NFC, simple
//! Unicode folding, without characters of no width and with every run of white space up to one line break as one blank (comment
//! and quote signs at the start of a following line included), or in the skeleton form of both (NFD without non-spacing marks),
//! and no letter, digit or `_` stands directly before or after it. Path, content, commit messages, name and address of author and
//! committer and the branch or ref name of the target are checked. Content in UTF-16 with a byte order mark is decoded first; any
//! other content that is no UTF-8 is searched as bytes without ASCII case; its line is `null`. An empty list never hits.
//!
//! No finding holds a value of the list, only the index of the entry.

use std::collections::BTreeSet;

use crate::code::Code;
use crate::eingabe::{Commit, Datei, DateiArt};
use crate::fund::Fund;
use crate::optionen::SperrEintrag;
use crate::text::{als_text, skelettform, treffer_wort, trifft_wort_bytes, vergleichsform};

/// The findings of stage 12 and the changes whose path itself hit (their `datei` is `null` in every finding, of every stage).
pub(crate) struct Treffer {
    /// The findings in the order of the contract.
    pub funde: Vec<Fund>,
    /// Indexes of the changes whose path holds an entry.
    pub pfad_aenderungen: BTreeSet<usize>,
}

/// The pairs (line, index of the entry) of every hit of `text`, in the compared form or in the skeleton form (N1), each pair once,
/// ordered by line, then entry.
fn zeilentreffer(liste: &[SperrEintrag], text: &str) -> BTreeSet<(usize, usize)> {
    let form = vergleichsform(text);
    let skelett = skelettform(text);
    let mut aus = BTreeSet::new();
    for (k, e) in liste.iter().enumerate() {
        for pos in treffer_wort(&form.text, &e.gefaltet) {
            aus.insert((form.zeile(pos), k));
        }
        for pos in treffer_wort(&skelett.text, &e.skelett) {
            aus.insert((skelett.zeile(pos), k));
        }
    }
    aus
}

/// The indexes of the entries that hit one of `texte` (each a short text without lines, such as a path or a name), in either form.
fn eintraege_in(liste: &[SperrEintrag], texte: &[&str]) -> Vec<usize> {
    let formen: Vec<(String, String)> = texte
        .iter()
        .map(|t| (vergleichsform(t).text, skelettform(t).text))
        .collect();
    (0..liste.len())
        .filter(|&k| {
            formen.iter().any(|(f, s)| {
                !treffer_wort(f, &liste[k].gefaltet).is_empty()
                    || !treffer_wort(s, &liste[k].skelett).is_empty()
            })
        })
        .collect()
}

/// Whether the path `pfad` holds an entry of the list (the same comparison as for the path of a change).
pub(crate) fn pfad_trifft(liste: &[SperrEintrag], pfad: &str) -> bool {
    !eintraege_in(liste, &[pfad]).is_empty()
}

/// Runs stage 12 over the changes `dateien` (with the index they carry in the input), over the commits (message, name and
/// address of author and committer) and over the branch or ref name `zweig` of the target.
pub(crate) fn pruefe(
    liste: &[SperrEintrag],
    dateien: &[(usize, &Datei)],
    commits: &[Commit],
    zweig: Option<&str>,
) -> Treffer {
    let mut aus = Treffer {
        funde: Vec::new(),
        pfad_aenderungen: BTreeSet::new(),
    };
    if liste.is_empty() {
        return aus;
    }
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        for k in eintraege_in(liste, &[&d.pfad]) {
            aus.pfad_aenderungen.insert(*i);
            aus.funde.push(Fund::in_aenderung(
                Code::Sperrliste,
                *i,
                &d.pfad,
                None,
                liste[k].art,
                Some(k + 1),
            ));
        }
        let Some(inhalt) = d.inhalt.as_deref() else {
            continue;
        };
        if let Some(text) = als_text(inhalt) {
            for (n, k) in zeilentreffer(liste, &text) {
                aus.funde.push(Fund::in_aenderung(
                    Code::Sperrliste,
                    *i,
                    &d.pfad,
                    Some(n),
                    liste[k].art,
                    Some(k + 1),
                ));
            }
        } else {
            let klein = inhalt.to_ascii_lowercase();
            for (k, e) in liste.iter().enumerate() {
                if trifft_wort_bytes(&klein, &e.suche, e.klein.len()) {
                    aus.funde.push(Fund::in_aenderung(
                        Code::Sperrliste,
                        *i,
                        &d.pfad,
                        None,
                        e.art,
                        Some(k + 1),
                    ));
                }
            }
        }
    }
    for (c, commit) in commits.iter().enumerate() {
        for (n, k) in zeilentreffer(liste, &commit.nachricht) {
            aus.funde.push(Fund::in_commit(
                Code::Sperrliste,
                c,
                Some(n),
                liste[k].art,
                Some(k + 1),
            ));
        }
        // Name and address of author and committer: one finding per entry, without a line, after the lines of the message.
        let personen = [
            commit.autor.name.as_str(),
            commit.autor.mail.as_str(),
            commit.committer.name.as_str(),
            commit.committer.mail.as_str(),
        ];
        for k in eintraege_in(liste, &personen) {
            aus.funde.push(Fund::in_commit(
                Code::Sperrliste,
                c,
                None,
                liste[k].art,
                Some(k + 1),
            ));
        }
    }
    // The branch or ref name of the target (a tag as well): a finding without change and without commit, after all others.
    if let Some(zweig) = zweig {
        for k in eintraege_in(liste, &[zweig]) {
            aus.funde
                .push(Fund::im_ziel(Code::Sperrliste, liste[k].art, Some(k + 1)));
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eingabe::Identitaet;
    use crate::fund::Art;
    use crate::optionen::Optionen;
    use serde_json::json;

    /// The list as the loader returns it: sorted by kind and value, so the index of a finding is host 1, customer 2, name 3.
    fn liste() -> Vec<SperrEintrag> {
        let w = json!({"export_tor": {"sperrliste": [
            {"art": "name", "wert": "Erika Beispiel"},
            {"art": "host", "wert": "intern.beispiel.invalid"},
            {"art": "kunde", "wert": "Beispielkunde"}]}});
        Optionen::laden(w.to_string().as_bytes())
            .expect("valid")
            .sperrliste
    }

    #[test]
    fn pfad_in_jeder_form() {
        let l = liste();
        // Only the skeleton form hits: the folded form keeps the diaeresis.
        assert!(pfad_trifft(&l, "beispielk\u{fc}nde/a.md"));
        // Only the folded form hits: the mark has no precomposed letter, so it stays between two words; the skeleton form drops
        // it and joins them.
        assert!(pfad_trifft(&l, "x\u{301}beispielkunde/a.md"));
        assert!(!pfad_trifft(&l, "xbeispielkunde/a.md"));
    }

    fn datei(pfad: &str, inhalt: &[u8]) -> Datei {
        Datei {
            pfad: pfad.to_owned(),
            art: DateiArt::Neu,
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

    fn lauf(dateien: &[Datei], commits: &[Commit]) -> Treffer {
        let indiziert: Vec<(usize, &Datei)> = dateien.iter().enumerate().collect();
        pruefe(&liste(), &indiziert, commits, None)
    }

    type Kurz<'a> = (
        Option<usize>,
        Option<usize>,
        Option<&'a str>,
        Option<usize>,
        Art,
        Option<usize>,
    );

    fn kurz(t: &Treffer) -> Vec<Kurz<'_>> {
        t.funde
            .iter()
            .map(|f| {
                (
                    f.aenderung,
                    f.commit,
                    f.datei.as_deref(),
                    f.zeile,
                    f.art,
                    f.eintrag,
                )
            })
            .collect()
    }

    #[test]
    fn name_host_und_kunde_mit_datei_und_zeile() {
        let t = lauf(
            &[
                datei("docs/a.md", b"Zeile eins\nKontakt: Erika Beispiel\n"),
                datei(
                    "conf/b.toml",
                    b"url = \"https://intern.beispiel.invalid/api\"\n",
                ),
                datei("docs/c.md", b"Titel\n\nProjekt fuer Beispielkunde.\n"),
                datei("src/d.rs", b"fn d() {}\n"),
            ],
            &[],
        );
        assert_eq!(
            kurz(&t),
            [
                (
                    Some(0),
                    None,
                    Some("docs/a.md"),
                    Some(2),
                    Art::Name,
                    Some(3)
                ),
                (
                    Some(1),
                    None,
                    Some("conf/b.toml"),
                    Some(1),
                    Art::Host,
                    Some(1)
                ),
                (
                    Some(2),
                    None,
                    Some("docs/c.md"),
                    Some(3),
                    Art::Kunde,
                    Some(2)
                ),
            ]
        );
        assert!(t.funde.iter().all(|f| f.stufe == Code::Sperrliste));
        assert!(t.pfad_aenderungen.is_empty());
    }

    #[test]
    fn ohne_gross_und_kleinschreibung_und_als_ganzes_wort() {
        let t = lauf(&[datei("a.md", b"ERIKA BEISPIEL hat freigegeben\n")], &[]);
        assert_eq!(t.funde.len(), 1);
        let t = lauf(
            &[datei("a.md", "ERIKA BEISPIEL und Beispielkunde".as_bytes())],
            &[],
        );
        assert_eq!(t.funde.len(), 2);
        let t = lauf(
            &[datei(
                "a.md",
                b"Erika Beispielhaft\nBeispielkunden-Liste\nsubintern.beispiel.invalid\n",
            )],
            &[],
        );
        assert_eq!(t.funde.len(), 0);
        let t = lauf(
            &[datei(
                "a.md",
                b"x intern.beispiel.invalid.example\nwww.intern.beispiel.invalid\n",
            )],
            &[],
        );
        assert_eq!(
            t.funde.iter().map(|f| f.zeile).collect::<Vec<_>>(),
            [Some(1), Some(2)]
        );
        let t = lauf(&[datei("a.md", b"abc\r\nErika Beispiel\r\n")], &[]);
        assert_eq!(t.funde[0].zeile, Some(2));
    }

    #[test]
    fn ein_fund_je_zeile_und_eintrag() {
        let t = lauf(
            &[datei(
                "a.md",
                b"Erika Beispiel, Erika Beispiel und Beispielkunde\nx\nBeispielkunde\n",
            )],
            &[],
        );
        assert_eq!(
            t.funde
                .iter()
                .map(|f| (f.zeile, f.eintrag))
                .collect::<Vec<_>>(),
            [(Some(1), Some(2)), (Some(1), Some(3)), (Some(3), Some(2))]
        );
    }

    #[test]
    fn treffer_im_pfad_ohne_inhalt() {
        let t = lauf(
            &[
                datei("kunden/beispielkunde/notiz.txt", b"ohne Inhalt\n"),
                datei("ok.md", b"x"),
            ],
            &[],
        );
        assert_eq!(
            kurz(&t),
            [(
                Some(0),
                None,
                Some("kunden/beispielkunde/notiz.txt"),
                None,
                Art::Kunde,
                Some(2)
            )]
        );
        assert_eq!(t.pfad_aenderungen.iter().copied().collect::<Vec<_>>(), [0]);
        let t = lauf(&[datei("Erika Beispiel/a.md", b"Erika Beispiel\n")], &[]);
        assert_eq!(
            t.funde.iter().map(|f| f.zeile).collect::<Vec<_>>(),
            [None, Some(1)]
        );
    }

    #[test]
    fn binaerdatei_als_bytes_ohne_zeile() {
        let t = lauf(
            &[datei(
                "bild.bin",
                b"\x00\x01INTERN.beispiel.invalid\x00\xff",
            )],
            &[],
        );
        assert_eq!(
            kurz(&t),
            [(Some(0), None, Some("bild.bin"), None, Art::Host, Some(1))]
        );
        let t = lauf(
            &[datei("bild.bin", b"\xffsubintern.beispiel.invalid\xff")],
            &[],
        );
        assert_eq!(t.funde.len(), 0);
        // The folding of letters beyond ASCII is not done for bytes.
        let t = lauf(
            &[datei("bild.bin", b"\xff Erika Beispiel \xfe Beispielkunde")],
            &[],
        );
        assert_eq!(
            t.funde.iter().map(|f| f.eintrag).collect::<Vec<_>>(),
            [Some(2), Some(3)]
        );
    }

    #[test]
    fn commit_nachrichten_mit_zeile() {
        let t = lauf(
            &[],
            &[commit("Erste\n"), commit("Fix\n\nfuer Beispielkunde\n")],
        );
        assert_eq!(
            kurz(&t),
            [(None, Some(1), None, Some(3), Art::Kunde, Some(2))]
        );
        assert_eq!(t.funde[0].stufe, Code::Sperrliste);
    }

    #[test]
    fn geloeschte_dateien_und_leere_liste() {
        let weg = Datei {
            pfad: "Erika Beispiel.md".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: None,
        };
        let t = pruefe(&liste(), &[(0, &weg)], &[], None);
        assert!(t.funde.is_empty() && t.pfad_aenderungen.is_empty());
        let d = datei("Erika Beispiel.md", b"Erika Beispiel");
        let t = pruefe(&[], &[(0, &d)], &[commit("Erika Beispiel")], None);
        assert_eq!(t.funde.len(), 0);
        let ohne_inhalt = Datei {
            pfad: "a.md".to_owned(),
            art: DateiArt::Neu,
            inhalt: None,
        };
        assert_eq!(
            pruefe(&liste(), &[(0, &ohne_inhalt)], &[], None)
                .funde
                .len(),
            0
        );
    }

    #[test]
    fn indizes_der_eingabe_bleiben() {
        let d = datei("a.md", b"Erika Beispiel");
        let t = pruefe(&liste(), &[(7, &d)], &[], None);
        assert_eq!(t.funde[0].aenderung, Some(7));
    }

    #[test]
    fn faltung_ueber_ascii_hinaus() {
        let w = json!({"export_tor": {"sperrliste": [{"art": "name", "wert": "Strasse ÄÖÜ"}]}});
        let l = Optionen::laden(w.to_string().as_bytes())
            .expect("valid")
            .sperrliste;
        let d = datei("a.md", "wohnt in strasse äöü.".as_bytes());
        assert_eq!(pruefe(&l, &[(0, &d)], &[], None).funde.len(), 1);
        let d = datei("a.md", "ſtrasse ÄÖÜ".as_bytes());
        assert_eq!(pruefe(&l, &[(0, &d)], &[], None).funde.len(), 1);
    }

    #[test]
    fn umbruch_leerraum_und_unicode() {
        for text in [
            "Kontakt: Erika\nBeispiel\n",
            "Kontakt: Erika\r\nBeispiel\r\n",
            "Kontakt: Erika  Beispiel\n",
            "Kontakt: Erika\tBeispiel\n",
            "Kontakt: Erika\u{a0}Beispiel\n",
            "Kontakt: Erika \n   Beispiel\n",
            "Kontakt: E\u{200b}rika Beispiel\n",
            "Kontakt: Erika Bei\u{feff}spiel\n",
            "Kontakt: ERIKA\u{2060} BEISPIEL\n",
        ] {
            let t = lauf(&[datei("a.md", text.as_bytes())], &[]);
            assert_eq!(
                t.funde
                    .iter()
                    .map(|f| (f.zeile, f.eintrag))
                    .collect::<Vec<_>>(),
                [(Some(1), Some(3))],
                "{text:?}"
            );
        }
        // A paragraph between the two words: no hit.
        let t = lauf(&[datei("a.md", b"Erika\n\nBeispiel\n")], &[]);
        assert_eq!(t.funde.len(), 0);
        let t = lauf(&[datei("a.md", b"Erika\r\n\r\nBeispiel\r\n")], &[]);
        assert_eq!(t.funde.len(), 0);
        // The line of a hit is the line of its first character.
        let t = lauf(&[datei("a.md", b"x\nKontakt Erika\nBeispiel\n")], &[]);
        assert_eq!(t.funde[0].zeile, Some(2));
        // NFD in the text, NFC in the list, and the other way round.
        let w = json!({"export_tor": {"sperrliste": [{"art": "name", "wert": "J\u{fc}rgen Beispiel"}]}});
        let l = Optionen::laden(w.to_string().as_bytes())
            .expect("valid")
            .sperrliste;
        let d = datei("a.md", "von Ju\u{308}rgen Beispiel".as_bytes());
        assert_eq!(pruefe(&l, &[(0, &d)], &[], None).funde.len(), 1);
        let w = json!({"export_tor": {"sperrliste": [{"art": "name", "wert": "Ju\u{308}rgen Beispiel"}]}});
        let l = Optionen::laden(w.to_string().as_bytes())
            .expect("valid")
            .sperrliste;
        let d = datei("a.md", "von J\u{fc}rgen Beispiel".as_bytes());
        assert_eq!(pruefe(&l, &[(0, &d)], &[], None).funde.len(), 1);
        // A commit message across one line break.
        let t = lauf(&[], &[commit("Fix\n\nfuer Erika\nBeispiel")]);
        assert_eq!(
            kurz(&t),
            [(None, Some(0), None, Some(3), Art::Name, Some(3))]
        );
    }

    #[test]
    fn homoglyphen_und_escapes_bleiben_offen() {
        for text in [
            "\u{415}rika Beispiel",
            "Erika&nbsp;Beispiel",
            "Erika%20Beispiel",
            "Erika_Beispiel",
        ] {
            let t = lauf(&[datei("a.md", text.as_bytes())], &[]);
            assert!(t.funde.is_empty(), "{text}");
        }
    }

    #[test]
    fn autor_committer_und_zweig() {
        let person = |name: &str, mail: &str| Identitaet {
            name: name.to_owned(),
            mail: mail.to_owned(),
        };
        let mut c1 = commit("ok");
        c1.autor = person("Beispielkunde Admin", "a@example.invalid");
        let mut c2 = commit("Erika Beispiel");
        c2.committer = person("x", "erika@intern.beispiel.invalid");
        let mut c3 = commit("ok");
        c3.autor = person("Erika Beispiel", "erika.beispiel@example.invalid");
        c3.committer = person("Erika Beispiel", "x@example.invalid");
        let d: [(usize, &Datei); 0] = [];
        let t = pruefe(
            &liste(),
            &d,
            &[c1, c2, c3],
            Some("kunde/beispielkunde-migration"),
        );
        assert_eq!(
            kurz(&t),
            [
                (None, Some(0), None, None, Art::Kunde, Some(2)),
                (None, Some(1), None, Some(1), Art::Name, Some(3)),
                (None, Some(1), None, None, Art::Host, Some(1)),
                (None, Some(2), None, None, Art::Name, Some(3)),
                (None, None, None, None, Art::Kunde, Some(2)),
            ]
        );
        assert!(t.pfad_aenderungen.is_empty());
        // A tag by its full ref name.
        let t = pruefe(
            &liste(),
            &d,
            &[commit("ok")],
            Some("refs/tags/beispielkunde-1.0"),
        );
        assert_eq!(kurz(&t), [(None, None, None, None, Art::Kunde, Some(2))]);
        assert_eq!(
            pruefe(&liste(), &d, &[commit("ok")], Some("feature/x"))
                .funde
                .len(),
            0
        );
    }

    #[test]
    fn utf16_mit_bom() {
        let mut b = vec![0xff, 0xfe];
        for e in "x\r\nKontakt: Erika Beispiel\r\n".encode_utf16() {
            b.extend(e.to_le_bytes());
        }
        let t = lauf(&[datei("a.txt", &b)], &[]);
        assert_eq!(
            kurz(&t),
            [(Some(0), None, Some("a.txt"), Some(2), Art::Name, Some(3))]
        );
    }

    #[test]
    fn pfad_mit_eintrag() {
        assert!(pfad_trifft(&liste(), ".claude/roles/beispielkunde.md"));
        assert!(!pfad_trifft(&liste(), ".claude/roles/pruefer.md"));
        assert!(!pfad_trifft(&[], "beispielkunde.md"));
    }
}
