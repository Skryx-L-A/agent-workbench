//! The block list (A81, contract section 9.4), stage 12: an entry hits when its value stands in the text after NFC, simple
//! Unicode folding, without characters of no width and with every run of white space up to one line break as one blank (comment
//! and quote signs at the start of a following line included), or in the skeleton form of both (NFD without non-spacing marks),
//! and no letter, digit or `_` stands directly before or after it. Path, content, commit messages, name and address of author and
//! committer and the branch or ref name of the target are checked. Content in UTF-16 with a byte order mark is decoded first; any
//! other content that is no UTF-8 is searched as bytes without ASCII case; its line is `null`. An empty list never hits.
//!
//! No finding holds a value of the list, only the index of the entry.

use std::collections::{BTreeSet, HashMap};

use aho_corasick::AhoCorasick;

use crate::code::Code;
use crate::eingabe::{Commit, Datei, DateiArt};
use crate::fund::Fund;
use crate::optionen::SperrEintrag;
use crate::text::{als_text, ist_wort, skelettform, vergleichsform};

/// The findings of stage 12 and the changes whose path itself hit (their `datei` is `null` in every finding, of every stage).
pub(crate) struct Treffer {
    /// The findings in the order of the contract.
    pub funde: Vec<Fund>,
    /// Indexes of the changes whose path holds an entry.
    pub pfad_aenderungen: BTreeSet<usize>,
}

/// One Aho-Corasick automaton over the distinct values of one form that are not empty, with the entries behind each value.
struct Automat {
    /// `None` when no value of this form is longer than nothing: then nothing hits.
    suche: Option<AhoCorasick>,
    /// For each pattern of the automaton the indexes of the entries with that value, ascending.
    eintraege: Vec<Vec<usize>>,
}

impl Automat {
    /// The automaton over `werte`, one value per entry in the order of the list. An empty value never hits.
    fn neu<'a>(werte: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut muster: Vec<&[u8]> = Vec::new();
        let mut eintraege: Vec<Vec<usize>> = Vec::new();
        let mut index: HashMap<&[u8], usize> = HashMap::new();
        for (k, w) in werte.enumerate().filter(|(_, w)| !w.is_empty()) {
            let p = *index.entry(w).or_insert_with(|| {
                muster.push(w);
                eintraege.push(Vec::new());
                eintraege.len() - 1
            });
            eintraege[p].push(k);
        }
        // At most 1024 values of at most 256 bytes (the loader): far below every limit of the crate.
        let suche = (!muster.is_empty())
            .then(|| AhoCorasick::new(&muster).expect("the automaton of the block list builds"));
        Self { suche, eintraege }
    }

    /// Every hit in `heu` as start, end and the entries of its value; overlapping hits and hits of a value that is a prefix or
    /// a part of another value included (overlapping search of the standard match kind).
    fn treffer<'h>(
        &'h self,
        heu: &'h [u8],
    ) -> impl Iterator<Item = (usize, usize, &'h [usize])> + 'h {
        self.suche.iter().flat_map(move |s| {
            s.find_overlapping_iter(heu).map(move |m| {
                (
                    m.start(),
                    m.end(),
                    self.eintraege[m.pattern().as_usize()].as_slice(),
                )
            })
        })
    }

    /// The start and the entries of every hit in the text `heu` with no letter, digit or `_` directly before or after it. A hit
    /// starts and ends at a character boundary, since the value is UTF-8 as well.
    fn treffer_wort<'h>(&'h self, heu: &'h str) -> impl Iterator<Item = (usize, &'h [usize])> + 'h {
        self.treffer(heu.as_bytes())
            .filter(move |&(start, ende, _)| {
                heu[..start]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !ist_wort(c))
                    && heu[ende..].chars().next().is_none_or(|c| !ist_wort(c))
            })
            .map(|(start, _, k)| (start, k))
    }

    /// The entries of every hit in the bytes `heu` (ASCII lower case) with no ASCII letter, digit or `_` directly before or after
    /// it. A byte of 0x80 or more counts as no word character, so that a hit next to it stays a hit (fail closed).
    fn treffer_bytes<'h>(&'h self, heu: &'h [u8]) -> impl Iterator<Item = &'h [usize]> + 'h {
        let frei = |b: Option<&u8>| b.is_none_or(|&b| !(b.is_ascii_alphanumeric() || b == b'_'));
        self.treffer(heu)
            .filter(move |&(start, ende, _)| {
                frei(start.checked_sub(1).and_then(|i| heu.get(i))) && frei(heu.get(ende))
            })
            .map(|(_, _, k)| k)
    }
}

/// The search of stage 12: one automaton per form over all entries of the list (compared form, skeleton form, bytes in ASCII
/// lower case), so that a text is read once per form and not once per entry. Built once per decision.
pub(crate) struct Suche<'l> {
    liste: &'l [SperrEintrag],
    gefaltet: Automat,
    skelett: Automat,
    klein: Automat,
}

impl<'l> Suche<'l> {
    /// The search over the entries of `liste`.
    pub(crate) fn neu(liste: &'l [SperrEintrag]) -> Self {
        Self {
            liste,
            gefaltet: Automat::neu(liste.iter().map(|e| e.gefaltet.as_bytes())),
            skelett: Automat::neu(liste.iter().map(|e| e.skelett.as_bytes())),
            klein: Automat::neu(liste.iter().map(|e| e.klein.as_slice())),
        }
    }
}

/// The pairs (line, index of the entry) of every hit of `text`, in the compared form or in the skeleton form (N1), each pair once,
/// ordered by line, then entry.
fn zeilentreffer(suche: &Suche<'_>, text: &str) -> BTreeSet<(usize, usize)> {
    let mut aus = BTreeSet::new();
    for (form, automat) in [
        (vergleichsform(text), &suche.gefaltet),
        (skelettform(text), &suche.skelett),
    ] {
        for (pos, eintraege) in automat.treffer_wort(&form.text) {
            let zeile = form.zeile(pos);
            aus.extend(eintraege.iter().map(|&k| (zeile, k)));
        }
    }
    aus
}

/// The indexes of the entries that hit one of `texte` (each a short text without lines, such as a path or a name), in either form,
/// ascending.
fn eintraege_in(suche: &Suche<'_>, texte: &[&str]) -> BTreeSet<usize> {
    let mut aus = BTreeSet::new();
    for t in texte {
        for (form, automat) in [
            (vergleichsform(t), &suche.gefaltet),
            (skelettform(t), &suche.skelett),
        ] {
            for (_, eintraege) in automat.treffer_wort(&form.text) {
                aus.extend(eintraege);
            }
        }
    }
    aus
}

impl Suche<'_> {
    /// Whether the path `pfad` holds an entry of the list (the same comparison as for the path of a change).
    pub(crate) fn pfad_trifft(&self, pfad: &str) -> bool {
        !eintraege_in(self, &[pfad]).is_empty()
    }

    /// Runs stage 12 over the changes `dateien` (with the index they carry in the input), over the commits (message, name and
    /// address of author and committer) and over the branch or ref name `zweig` of the target.
    pub(crate) fn pruefe(
        &self,
        dateien: &[(usize, &Datei)],
        commits: &[Commit],
        zweig: Option<&str>,
    ) -> Treffer {
        pruefe_mit(self, dateien, commits, zweig)
    }
}

/// [`Suche::pfad_trifft`] with a search built for this one call (the tests).
#[cfg(test)]
pub(crate) fn pfad_trifft(liste: &[SperrEintrag], pfad: &str) -> bool {
    Suche::neu(liste).pfad_trifft(pfad)
}

/// [`Suche::pruefe`] with a search built for this one call (the tests).
#[cfg(test)]
pub(crate) fn pruefe(
    liste: &[SperrEintrag],
    dateien: &[(usize, &Datei)],
    commits: &[Commit],
    zweig: Option<&str>,
) -> Treffer {
    Suche::neu(liste).pruefe(dateien, commits, zweig)
}

/// Stage 12 with the search `suche` (see [`Suche::pruefe`]).
fn pruefe_mit(
    suche: &Suche<'_>,
    dateien: &[(usize, &Datei)],
    commits: &[Commit],
    zweig: Option<&str>,
) -> Treffer {
    let liste = suche.liste;
    let mut aus = Treffer {
        funde: Vec::new(),
        pfad_aenderungen: BTreeSet::new(),
    };
    if liste.is_empty() {
        return aus;
    }
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        for k in eintraege_in(suche, &[&d.pfad]) {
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
            for (n, k) in zeilentreffer(suche, &text) {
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
            let getroffen: BTreeSet<usize> = suche
                .klein
                .treffer_bytes(&klein)
                .flatten()
                .copied()
                .collect();
            for k in getroffen {
                aus.funde.push(Fund::in_aenderung(
                    Code::Sperrliste,
                    *i,
                    &d.pfad,
                    None,
                    liste[k].art,
                    Some(k + 1),
                ));
            }
        }
    }
    for (c, commit) in commits.iter().enumerate() {
        for (n, k) in zeilentreffer(suche, &commit.nachricht) {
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
        for k in eintraege_in(suche, &personen) {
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
        for k in eintraege_in(suche, &[zweig]) {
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

    /// The search before Aho-Corasick, word for word: one scan of the text per entry and form. The comparison below holds the
    /// new search against it.
    mod alt {
        use std::collections::BTreeSet;

        use crate::code::Code;
        use crate::eingabe::{Commit, Datei, DateiArt};
        use crate::fund::Fund;
        use crate::optionen::SperrEintrag;
        use crate::text::{als_text, skelettform, treffer_wort, trifft_wort_bytes, vergleichsform};

        use super::Treffer;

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

        pub(super) fn pfad_trifft(liste: &[SperrEintrag], pfad: &str) -> bool {
            !eintraege_in(liste, &[pfad]).is_empty()
        }

        pub(super) fn pruefe(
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
            if let Some(zweig) = zweig {
                for k in eintraege_in(liste, &[zweig]) {
                    aus.funde
                        .push(Fund::im_ziel(Code::Sperrliste, liste[k].art, Some(k + 1)));
                }
            }
            aus
        }
    }

    /// A small fixed generator (xorshift), so that every run sees the same inputs.
    struct Zufall(u64);

    impl Zufall {
        fn zahl(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(n).expect("small")).expect("small")
        }

        fn wahl<'a>(&mut self, aus: &[&'a str]) -> &'a str {
            aus[self.zahl(aus.len())]
        }

        fn text(&mut self, aus: &[&str], laenge: usize) -> String {
            (0..self.zahl(laenge + 1)).map(|_| self.wahl(aus)).collect()
        }

        /// A text of pieces as [`Self::text`]; in half of the cases one of `werte` stands in its middle, as written, in upper or
        /// lower case, or with each blank turned into a line break and a comment sign, so that many inputs hit near a border.
        fn text_mit(&mut self, aus: &[&str], laenge: usize, werte: &[String]) -> String {
            let vorn = self.text(aus, laenge / 2);
            let hinten = self.text(aus, laenge / 2);
            if werte.is_empty() || self.zahl(2) == 0 {
                return vorn + &hinten;
            }
            let w = &werte[self.zahl(werte.len())];
            let w = match self.zahl(4) {
                0 => w.to_uppercase(),
                1 => w.to_lowercase(),
                2 => w.replace(' ', "\n// "),
                _ => w.clone(),
            };
            vorn + &w + &hinten
        }
    }

    /// Pieces of values: letters that fold alike, NFC and NFD, marks, characters of no width, word and non-word characters.
    const WERTSTUECKE: &[&str] = &[
        "a", "a", "a", "b", "ab", "A", "\u{e4}", "a\u{308}", "\u{c4}", "\u{df}", "\u{17f}", "s",
        " ", "_", "-", ".", "\u{e9}", "e\u{301}", "\u{301}", "\u{130}", "i", "1", "\u{3c2}",
        "\u{3a3}", "\u{200b}", "\u{ad}", "\u{a0}",
    ];

    /// Pieces of texts: the pieces of values and line breaks, white space, comment and quote signs.
    const TEXTSTUECKE: &[&str] = &[
        "a", "a", "a", "a", "b", "ab", "A", "\u{e4}", "a\u{308}", "\u{c4}", "\u{df}", "ss",
        "\u{17f}", "s", " ", "  ", "\n", "\r\n", "\n\n", "\t", "_", "-", ".", "/", "// ", "# ",
        "> ", " * ", "\u{200b}", "\u{ad}", "\u{301}", "\u{e9}", "e\u{301}", "\u{130}", "i", "1",
        "x", "\u{a0}", "\u{3c2}", "\u{3c3}", "\u{3a3}", "\u{feff}",
    ];

    /// The list of `werte` as the loader returns it, or `None` when the loader refuses it (too short, twice, control signs).
    fn geladen(werte: &[(&str, String)]) -> Option<Vec<SperrEintrag>> {
        let l: Vec<_> = werte
            .iter()
            .map(|(art, wert)| json!({"art": art, "wert": wert}))
            .collect();
        let w = json!({"export_tor": {"sperrliste": l}});
        Optionen::laden(w.to_string().as_bytes())
            .ok()
            .map(|o| o.sperrliste)
    }

    /// A content: UTF-8, UTF-16 with a byte order mark, or bytes that are no UTF-8 (searched as bytes).
    fn inhalt(z: &mut Zufall, werte: &[String]) -> Vec<u8> {
        let text = z.text_mit(TEXTSTUECKE, 40, werte);
        match z.zahl(6) {
            0 => {
                let mut b = text.into_bytes();
                let stelle = z.zahl(b.len() + 1);
                b.insert(stelle, 0xff);
                b
            }
            1 => {
                let mut b = vec![0xff, 0xfe];
                for e in text.encode_utf16() {
                    b.extend(e.to_le_bytes());
                }
                b
            }
            _ => text.into_bytes(),
        }
    }

    /// Compares the new search with the old one on one input, finding for finding and path for path.
    fn vergleiche(
        liste: &[SperrEintrag],
        dateien: &[Datei],
        commits: &[Commit],
        zweig: Option<&str>,
    ) {
        let indiziert: Vec<(usize, &Datei)> = dateien.iter().enumerate().collect();
        let suche = Suche::neu(liste);
        let neu = suche.pruefe(&indiziert, commits, zweig);
        let vorher = alt::pruefe(liste, &indiziert, commits, zweig);
        assert_eq!(neu.funde, vorher.funde, "{dateien:?} {commits:?} {zweig:?}");
        assert_eq!(neu.pfad_aenderungen, vorher.pfad_aenderungen);
        for d in dateien {
            assert_eq!(
                suche.pfad_trifft(&d.pfad),
                alt::pfad_trifft(liste, &d.pfad),
                "{:?}",
                d.pfad
            );
        }
    }

    #[test]
    fn gleich_der_alten_suche_auf_erzeugten_eingaben() {
        let arten = ["name", "host", "kunde"];
        let mut z = Zufall(0x9e37_79b9_7f4a_7c15);
        let mut verglichen = 0;
        let mut mit_funden = 0;
        // Up to 2000 lists the loader takes (it refuses about half of the drawn ones), in at most 10000 rounds.
        for runde in 0..10_000 {
            if verglichen == 2000 {
                break;
            }
            let werte: Vec<(&str, String)> = if runde % 5 == 0 {
                // Values that are prefixes, suffixes and parts of each other: repetitions of one piece.
                (0..=z.zahl(8))
                    .map(|_| {
                        let n = 3 + z.zahl(6);
                        let kern = ["a", "a ", "ab", "a\u{308}", "A"][z.zahl(5)].repeat(n);
                        (z.wahl(&arten), kern)
                    })
                    .collect()
            } else {
                (0..=z.zahl(6))
                    .map(|_| (z.wahl(&arten), z.text(WERTSTUECKE, 8)))
                    .collect()
            };
            let Some(liste) = geladen(&werte) else {
                continue;
            };
            let werte: Vec<String> = werte.into_iter().map(|(_, w)| w).collect();
            let dateien: Vec<Datei> = (0..z.zahl(4))
                .map(|_| Datei {
                    pfad: z.text_mit(WERTSTUECKE, 10, &werte),
                    art: if z.zahl(8) == 0 {
                        DateiArt::Geloescht
                    } else {
                        DateiArt::Neu
                    },
                    inhalt: (z.zahl(10) != 0).then(|| inhalt(&mut z, &werte)),
                })
                .collect();
            let commits: Vec<Commit> = (0..z.zahl(3))
                .map(|_| {
                    let mut c = commit(&z.text_mit(TEXTSTUECKE, 30, &werte));
                    c.autor.name = z.text_mit(WERTSTUECKE, 8, &werte);
                    c.committer.mail = z.text_mit(WERTSTUECKE, 8, &werte);
                    c
                })
                .collect();
            let zweig = (z.zahl(2) == 0).then(|| z.text_mit(WERTSTUECKE, 10, &werte));
            vergleiche(&liste, &dateien, &commits, zweig.as_deref());
            verglichen += 1;
            let indiziert: Vec<(usize, &Datei)> = dateien.iter().enumerate().collect();
            if !alt::pruefe(&liste, &indiziert, &commits, zweig.as_deref())
                .funde
                .is_empty()
            {
                mit_funden += 1;
            }
        }
        // The generator reaches both sides: inputs with and without findings.
        assert_eq!(verglichen, 2000);
        assert!(
            mit_funden > 300 && mit_funden < verglichen,
            "{mit_funden} of {verglichen}"
        );
    }

    #[test]
    fn gleich_der_alten_suche_bei_gegnerischen_eingaben() {
        // A chain of prefixes of one letter, a value with blanks, one that ends in a mark and a host; long runs of the letter.
        let mut werte: Vec<(&str, String)> = (3..40).map(|n| ("name", "a".repeat(n))).collect();
        werte.extend([
            ("kunde", "a a a".to_owned()),
            ("host", "aaa\u{301}".to_owned()),
            ("host", "AAAA.AAAA".to_owned()),
        ]);
        let liste = geladen(&werte).expect("valid");
        let lauf = "a".repeat(300);
        for text in [
            lauf.clone(),
            format!("{lauf} {lauf}\n{lauf}"),
            "a a a a a a a\na\n\na a".to_owned(),
            "aaa\u{301} aaa\u{301}aaa x_aaa aaa_ aaaa.aaaa.aaaa".to_owned(),
            format!("{}a", "a ".repeat(200)),
        ] {
            let mut bytes = text.clone().into_bytes();
            bytes.extend([0xff]);
            vergleiche(
                &liste,
                &[
                    datei("a.md", text.as_bytes()),
                    datei("b.bin", &bytes),
                    datei(&text, b""),
                ],
                &[commit(&text)],
                Some(&text),
            );
        }
        // Long values that differ only at the end (the form of the measurement, at a size the old search manages in a test).
        let werte: Vec<(&str, String)> = (0..64)
            .map(|i| ("name", format!("{}{i:04}", "a".repeat(250))))
            .collect();
        let liste = geladen(&werte).expect("valid");
        let text = format!("{} {}0063", "a".repeat(4096), "a".repeat(250));
        vergleiche(&liste, &[datei("a.md", text.as_bytes())], &[], None);
        assert_eq!(
            pruefe(&liste, &[(0, &datei("a.md", text.as_bytes()))], &[], None)
                .funde
                .iter()
                .map(|f| f.eintrag)
                .collect::<Vec<_>>(),
            [Some(64)]
        );
    }

    #[test]
    fn gleiche_form_trifft_jeden_eintrag() {
        // Three entries with one compared form, and one with the same skeleton only.
        let liste = geladen(&[
            ("name", "J\u{fc}rgen".to_owned()),
            ("name", "J\u{dc}RGEN".to_owned()),
            ("kunde", "j\u{fc}rgen".to_owned()),
            ("host", "jurgen".to_owned()),
        ])
        .expect("valid");
        let d = datei("a.md", "x\nvon J\u{fc}rgen\n".as_bytes());
        let t = pruefe(&liste, &[(0, &d)], &[], None);
        assert_eq!(
            t.funde
                .iter()
                .map(|f| (f.zeile, f.eintrag))
                .collect::<Vec<_>>(),
            [
                (Some(2), Some(1)),
                (Some(2), Some(2)),
                (Some(2), Some(3)),
                (Some(2), Some(4))
            ]
        );
        vergleiche(&liste, &[d], &[], None);
        vergleiche(
            &liste,
            &[datei("a.bin", b"\xffJ\xc3\xbcrgen jurgen")],
            &[],
            None,
        );
    }

    #[test]
    fn wert_ohne_vergleichsform_trifft_nur_als_bytes() {
        // Three characters of no width: the compared and the skeleton form are empty and never hit; the bytes still do.
        let wert = "\u{200b}\u{ad}\u{200b}";
        let liste =
            geladen(&[("name", wert.to_owned()), ("kunde", "abc".to_owned())]).expect("valid");
        let text = format!("x {wert} y abc");
        let mut bytes = text.clone().into_bytes();
        bytes.extend([0xff]);
        let dateien = [datei("a.md", text.as_bytes()), datei("b.bin", &bytes)];
        let t = pruefe(
            &liste,
            &[(0, &dateien[0]), (1, &dateien[1])],
            &[commit(&text)],
            Some(wert),
        );
        // The customer `abc` is entry 1, the value of no width entry 2.
        assert_eq!(
            t.funde
                .iter()
                .map(|f| (f.aenderung, f.commit, f.zeile, f.eintrag))
                .collect::<Vec<_>>(),
            [
                (Some(0), None, Some(1), Some(1)),
                (Some(1), None, None, Some(1)),
                (Some(1), None, None, Some(2)),
                (None, Some(0), Some(1), Some(1))
            ]
        );
        vergleiche(&liste, &dateien, &[commit(&text)], Some(wert));
    }
}
