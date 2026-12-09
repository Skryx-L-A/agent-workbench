//! Secrets (stage 13) and key paths (stage 14), contract section 9.5. Both rules look at text, never at a value: a finding names
//! the rule, the file and the line, not what stood there.
//!
//! Content that is no UTF-8 is searched as a whole; its line is `null` and it gives at most one finding per rule.

use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::code::Code;
use crate::eingabe::{Commit, Datei, DateiArt};
use crate::fund::{Art, Fund};
use crate::text::{als_text, zeilen};

/// The header line of a private key: five dashes, `BEGIN`, capital letters and blanks, `PRIVATE KEY` (the PGP form adds `BLOCK`),
/// five dashes.
static PEM_KOPF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY( BLOCK)?-----").expect("a fixed pattern compiles")
});

/// A known prefix of an access token (GitHub, GitLab, Slack, Anthropic) with at least 20 characters after it, or an access key
/// id of AWS: `AKIA` or `ASIA` and exactly 16 capital letters or digits, as a whole word (ASCII word boundary). The hyphen counts
/// as a token character, because the tokens of GitLab, Slack and Anthropic carry it.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(ghp_|gho_|ghu_|ghs_|ghr_|github_pat_|glpat-|xox[abprs]-|xapp-|sk-ant-)[A-Za-z0-9_-]{20}|(?-u:\b)(AKIA|ASIA)[0-9A-Z]{16}(?-u:\b)",
    )
    .expect("a fixed pattern compiles")
});

/// File endings that mark a key file (compared without ASCII case).
const ENDUNGEN: [&[u8]; 8] = [
    b"pem", b"key", b"p12", b"pfx", b"kdbx", b"ppk", b"jks", b"p8",
];

/// Names of key files without an ending (compared without ASCII case).
const NAMEN: [&[u8]; 6] = [
    b"id_rsa",
    b"id_ecdsa",
    b"id_ed25519",
    b"id_dsa",
    b"id_ecdsa_sk",
    b"id_ed25519_sk",
];

/// Characters that may follow the ending of a key file and still end the word.
const WORTENDE: &[u8] = b"\"'`),;:!?]}>.";

/// The lines to look at: numbered lines of a text (UTF-8, or UTF-16 with a byte order mark, see [`als_text`]), or the whole
/// content as one unnumbered piece.
fn stuecke(inhalt: &[u8]) -> Vec<(Option<usize>, Vec<u8>)> {
    match als_text(inhalt) {
        Some(text) => zeilen(&text)
            .map(|(n, z)| (Some(n), z.as_bytes().to_vec()))
            .collect(),
        None => vec![(None, inhalt.to_vec())],
    }
}

fn ist_namenszeichen(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// True when `heu` holds a `.ssh` segment followed by `/` or `\` and a name.
fn ssh_ordner(heu: &[u8]) -> bool {
    let n = heu.len();
    (0..n).any(|i| {
        let segment = heu[i..].len() >= 5
            && heu[i] == b'.'
            && heu[i + 1..i + 4].eq_ignore_ascii_case(b"ssh")
            && matches!(heu[i + 4], b'/' | b'\\');
        let davor = i == 0 || !(ist_namenszeichen(heu[i - 1]) || heu[i - 1] == b'.');
        let name = heu
            .get(i + 5)
            .is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'/' | b'\\'));
        segment && davor && name
    })
}

/// True when `rest` begins with `.pub` and the word ends there.
fn ist_pub(rest: &[u8]) -> bool {
    rest.len() >= 4
        && rest[..4].eq_ignore_ascii_case(b".pub")
        && rest.get(4).is_none_or(|b| !ist_namenszeichen(*b))
}

/// True when `heu` holds a word that ends in a key-file ending, or the name of a key file without `.pub`.
fn schluesseldatei(heu: &[u8]) -> bool {
    let endung = (1..heu.len()).any(|i| {
        if heu[i] != b'.' || heu[i - 1].is_ascii_whitespace() {
            return false;
        }
        ENDUNGEN.iter().any(|e| {
            let ende = i + 1 + e.len();
            heu.len() >= ende
                && heu[i + 1..ende].eq_ignore_ascii_case(e)
                && heu
                    .get(ende)
                    .is_none_or(|b| b.is_ascii_whitespace() || WORTENDE.contains(b))
        })
    });
    endung
        || (0..heu.len()).any(|i| {
            let davor = i == 0 || !ist_namenszeichen(heu[i - 1]);
            davor
                && NAMEN.iter().any(|name| {
                    let ende = i + name.len();
                    heu.len() >= ende
                        && heu[i..ende].eq_ignore_ascii_case(name)
                        && heu.get(ende).is_none_or(|b| !ist_namenszeichen(*b))
                        && !ist_pub(&heu[ende..])
                })
        })
}

/// Stage 13: a private-key header or an access-token prefix in a change or in a commit message. One finding per line and rule.
pub(crate) fn geheimnisse(dateien: &[(usize, &Datei)], commits: &[Commit]) -> Vec<Fund> {
    let mut aus = Vec::new();
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        let Some(inhalt) = d.inhalt.as_deref() else {
            continue;
        };
        for (n, stueck) in stuecke(inhalt) {
            if PEM_KOPF.is_match(&stueck) {
                aus.push(Fund::in_aenderung(
                    Code::Geheimnis,
                    *i,
                    &d.pfad,
                    n,
                    Art::PemKopf,
                    None,
                ));
            }
            if TOKEN.is_match(&stueck) {
                aus.push(Fund::in_aenderung(
                    Code::Geheimnis,
                    *i,
                    &d.pfad,
                    n,
                    Art::TokenPraefix,
                    None,
                ));
            }
        }
    }
    for (c, commit) in commits.iter().enumerate() {
        for (n, zeile) in zeilen(&commit.nachricht) {
            if PEM_KOPF.is_match(zeile.as_bytes()) {
                aus.push(Fund::in_commit(
                    Code::Geheimnis,
                    c,
                    Some(n),
                    Art::PemKopf,
                    None,
                ));
            }
            if TOKEN.is_match(zeile.as_bytes()) {
                aus.push(Fund::in_commit(
                    Code::Geheimnis,
                    c,
                    Some(n),
                    Art::TokenPraefix,
                    None,
                ));
            }
        }
    }
    aus
}

/// Stage 14: a `.ssh` folder or a key file in the path of a change, a `.ssh` path or a key file in its content. One finding per line at most, the
/// `.ssh` folder first.
pub(crate) fn schluesselpfade(dateien: &[(usize, &Datei)]) -> Vec<Fund> {
    let mut aus = Vec::new();
    for (i, d) in dateien.iter().filter(|(_, d)| d.art != DateiArt::Geloescht) {
        // The path gives at most one finding as well: a `.ssh` folder as a part of it first, then a key file.
        let im_pfad = if ssh_ordner(d.pfad.as_bytes()) {
            Some(Art::SshOrdner)
        } else {
            schluesseldatei(d.pfad.as_bytes()).then_some(Art::Schluesseldatei)
        };
        if let Some(art) = im_pfad {
            aus.push(Fund::in_aenderung(
                Code::Schluesselpfad,
                *i,
                &d.pfad,
                None,
                art,
                None,
            ));
        }
        let Some(inhalt) = d.inhalt.as_deref() else {
            continue;
        };
        for (n, stueck) in stuecke(inhalt) {
            if ssh_ordner(&stueck) {
                aus.push(Fund::in_aenderung(
                    Code::Schluesselpfad,
                    *i,
                    &d.pfad,
                    n,
                    Art::SshOrdner,
                    None,
                ));
            } else if schluesseldatei(&stueck) {
                aus.push(Fund::in_aenderung(
                    Code::Schluesselpfad,
                    *i,
                    &d.pfad,
                    n,
                    Art::Schluesseldatei,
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

    type Treffer = (Option<usize>, Option<usize>, Option<usize>, Art);

    fn stufe13(d: &[Datei], c: &[Commit]) -> Vec<Treffer> {
        let idx: Vec<(usize, &Datei)> = d.iter().enumerate().collect();
        geheimnisse(&idx, c)
            .iter()
            .map(|f| (f.aenderung, f.commit, f.zeile, f.art))
            .collect()
    }

    fn stufe14(d: &[Datei]) -> Vec<(usize, Option<usize>, Art)> {
        let idx: Vec<(usize, &Datei)> = d.iter().enumerate().collect();
        schluesselpfade(&idx)
            .iter()
            .map(|f| (f.aenderung.expect("change"), f.zeile, f.art))
            .collect()
    }

    #[test]
    fn pem_kopf() {
        for text in [
            concat!(
                "-----",
                "BEGIN \
                PRIVATE KEY-----"
            ),
            concat!(
                "-----",
                "BEGIN RSA \
                PRIVATE KEY-----"
            ),
            concat!(
                "-----",
                "BEGIN OPENSSH \
                PRIVATE KEY-----"
            ),
            concat!(
                "-----",
                "BEGIN ENCRYPTED \
                PRIVATE KEY-----"
            ),
            concat!(
                "-----",
                "BEGIN BEISPIEL \
                PRIVATE KEY-----"
            ),
            concat!(
                "-----",
                "BEGIN PGP \
                PRIVATE KEY BLOCK-----"
            ),
            concat!(
                "  x -----",
                "BEGIN EC \
                PRIVATE KEY----- y"
            ),
        ] {
            assert!(PEM_KOPF.is_match(text.as_bytes()), "{text}");
        }
        for text in [
            "BEGIN \
                PRIVATE KEY",
            "----BEGIN \
                PRIVATE KEY-----",
            concat!(
                "-----",
                "BEGIN \
                PRIVATE KEY----"
            ),
            concat!("-----", "BEGINPRIVATE KEY-----"),
            concat!("-----", "BEGIN private key-----"),
            concat!("-----", "BEGIN PUBLIC KEY-----"),
            concat!("-----", "BEGIN CERTIFICATE-----"),
            concat!("-----", "BEGIN PRIVATE-----"),
            concat!("-----", "BEGIN 9 PRIVATE KEY-----"),
            "-----END PRIVATE KEY-----",
            "BEGIN PRIVATE ohne Striche",
        ] {
            assert!(!PEM_KOPF.is_match(text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn token_praefixe() {
        let rest = "BEISPIELBEISPIELBEISP";
        assert_eq!(rest.len(), 21);
        for praefix in [
            "ghp_",
            "gho_",
            "ghu_",
            "ghs_",
            "ghr_",
            "github_pat_",
            "glpat-",
            "xox\
                b-",
            "xox\
                p-",
            "xox\
                a-",
            "xoxr-",
            "xoxs-",
            "xapp-",
            "sk-ant-",
        ] {
            let text = format!("let t = \"{praefix}{rest}\";");
            assert!(TOKEN.is_match(text.as_bytes()), "{praefix}");
            let kurz = format!("{praefix}{}", &rest[..19]);
            assert!(!TOKEN.is_match(kurz.as_bytes()), "{praefix} 19");
            let genau = format!("{praefix}{}", &rest[..20]);
            assert!(TOKEN.is_match(genau.as_bytes()), "{praefix} 20");
        }
        for text in [
            "ghx_BEISPIELBEISPIELBEISPIEL",
            "ghp BEISPIELBEISPIELBEISPIEL",
            "xoxz-BEISPIELBEISPIELBEISPIEL",
            "akiaBEISPIELBEISPIELBEISPIEL",
            concat!("sk-", "BEISPIELBEISPIELBEISPIEL"),
        ] {
            assert!(!TOKEN.is_match(text.as_bytes()), "{text}");
        }
        assert!(TOKEN.is_match(concat!("sk-ant-", "api03-BEISPIEL-BEISPIEL-BEISPIEL").as_bytes()));
        assert!(!TOKEN.is_match(b"sk-ant-api03 BEISPIEL BEISPIEL BEISPIEL"));
        assert!(
            TOKEN.is_match(
                concat!(
                    "xox\
            b-",
                    "123-456-abcdefghijklmnop"
                )
                .as_bytes()
            )
        );
    }

    #[test]
    fn stufe_13_in_dateien_und_commits() {
        let d = [
            datei(
                "src/config.rs",
                concat!("let t = \"ghp_", "BEISPIELBEISPIELBEISPIEL\";\n").as_bytes(),
            ),
            datei(
                "conf/s.txt",
                concat!(
                    "x\n-----",
                    "BEGIN BEISPIEL \
                        PRIVATE KEY-----\nnur-ein-beispiel\n"
                )
                .as_bytes(),
            ),
            datei("src/ok.rs", b"fn ok() {}\n"),
            datei(
                "both.txt",
                concat!(
                    "-----",
                    "BEGIN \
                        PRIVATE KEY----- ghp_",
                    "BEISPIELBEISPIELBEISPIEL\nzwei\nAKIA",
                    "BEISPIEL12345678\n"
                )
                .as_bytes(),
            ),
        ];
        let c = [
            commit(concat!("Fix\n\ntoken ghp_", "BEISPIELBEISPIELBEISPIEL")),
            commit("ok"),
        ];
        assert_eq!(
            stufe13(&d, &c),
            [
                (Some(0), None, Some(1), Art::TokenPraefix),
                (Some(1), None, Some(2), Art::PemKopf),
                (Some(3), None, Some(1), Art::PemKopf),
                (Some(3), None, Some(1), Art::TokenPraefix),
                (Some(3), None, Some(3), Art::TokenPraefix),
                (None, Some(0), Some(3), Art::TokenPraefix),
            ]
        );
        let f = geheimnisse(&[(0, &d[0])], &[]);
        assert_eq!(f[0].stufe, Code::Geheimnis);
        assert_eq!(
            (f[0].datei.as_deref(), f[0].eintrag),
            (Some("src/config.rs"), None)
        );
        let cf = geheimnisse(&[], &c);
        assert_eq!(
            (cf[0].stufe, cf[0].datei.clone(), cf[0].eintrag),
            (Code::Geheimnis, None, None)
        );
    }

    #[test]
    fn stufe_13_pem_kopf_in_commit_und_binaer() {
        let c = [commit(concat!(
            "a\n-----",
            "BEGIN RSA \
            PRIVATE KEY-----\n"
        ))];
        assert_eq!(stufe13(&[], &c), [(None, Some(0), Some(2), Art::PemKopf)]);
        let d = [
            datei(
                "b.bin",
                &[
                    b"\xff\x00".as_slice(),
                    concat!(
                        "-----",
                        "BEGIN \
                        PRIVATE KEY-----\n"
                    )
                    .as_bytes(),
                    b"\xfe ghp_".as_slice(),
                    b"BEISPIELBEISPIELBEISPIEL",
                ]
                .concat(),
            ),
            datei("c.bin", b"\xff\x00 sauber"),
        ];
        assert_eq!(
            stufe13(&d, &[]),
            [
                (Some(0), None, None, Art::PemKopf),
                (Some(0), None, None, Art::TokenPraefix)
            ]
        );
    }

    #[test]
    fn stufe_13_ohne_geloeschte_und_ohne_inhalt() {
        let weg = Datei {
            pfad: "a".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: Some(
                concat!(
                    "-----",
                    "BEGIN \
                    PRIVATE KEY-----"
                )
                .as_bytes()
                .to_vec(),
            ),
        };
        let leer = Datei {
            pfad: "b".to_owned(),
            art: DateiArt::Neu,
            inhalt: None,
        };
        assert_eq!(geheimnisse(&[(0, &weg), (1, &leer)], &[]).len(), 0);
    }

    #[test]
    fn ssh_ordner_im_inhalt() {
        for text in [
            "Der Schluessel liegt unter /home/beispiel/.ssh/id_beispiel",
            ".ssh/config",
            "cp x ~/.ssh/known_hosts",
            "C:\\Users\\x\\.ssh\\config",
            "\"/root/.SSH/a\"",
            "a .ssh/b",
            "/.ssh/.x",
        ] {
            assert!(ssh_ordner(text.as_bytes()), "{text}");
        }
        for text in [
            "der Ordner .ssh",
            "der Ordner .ssh/",
            ".ssh/ ",
            ".ssh//a",
            ".ssh\\\\a",
            "x.ssh/a",
            "a_.ssh/b",
            "a-.ssh/b",
            "..ssh/a",
            ".sshx/a",
            ".ssh",
            "ssh/a",
            ".ss/a",
            ".ssh a",
            "",
        ] {
            assert!(!ssh_ordner(text.as_bytes()), "{text}");
        }
    }

    #[test]
    fn schluesseldatei_endungen() {
        for text in [
            "deploy/server.key",
            "a.pem",
            "x.P12",
            "x.pfx",
            "tresor.kdbx",
            "putty.ppk",
            "Dateien: a.key, b.pem.",
            "(a.key)",
            "\"a.key\"",
            "a.key\n",
            "a.key\tb",
            "a.b.key",
            "a.key.",
            "a.key;",
            "a.key:",
            "a.key!",
            "a.key?",
            "a.key]",
            "a.key}",
            "a.key>",
            "a.key'",
            "a.key`",
            "-.key",
        ] {
            assert!(schluesseldatei(text.as_bytes()), "{text:?}");
        }
        for text in [
            "src/keyboard.rs",
            "key.rs und schluessel.keyboard",
            "a.keys",
            "a.key-x",
            "a.key_x",
            "a.key/b",
            "a.key\\b",
            "a.pem1",
            "a.pe",
            "a.p1",
            "keypem",
            " .key",
            "x .key",
            ".key",
            "",
            "a.pub",
        ] {
            assert!(!schluesseldatei(text.as_bytes()), "{text:?}");
        }
        // The ending is compared at the position of every dot, not only the first one.
        assert!(schluesseldatei(b"a.rs b.rs c.key"));
        assert!(!schluesseldatei(b"a.rs b.rs c.rk"));
    }

    #[test]
    fn schluesseldatei_namen() {
        for text in [
            "id_rsa",
            "keys/id_rsa",
            "ID_ED25519",
            "~/id_ecdsa ",
            "id_dsa.bak",
            "\"id_rsa\"",
            "x id_rsa.pub.bak id_rsa",
            "(id_rsa)",
            ".id_rsa",
            "id_rsa.publisher",
            "id_rsa.pubx",
            "id_rsa.pub_",
        ] {
            assert!(schluesseldatei(text.as_bytes()), "{text:?}");
        }
        for text in [
            "id_rsa.pub",
            "keys/id_rsa.pub",
            "id_rsa.PUB",
            "id_rsa.pub ",
            "id_rsa.pub)",
            "id_rsa_neu",
            "my_id_rsa",
            "xid_rsa",
            "id_rsa-x",
            "id_rsax",
            "-id_rsa",
            "id_rs",
            "id_ecdsax",
            "id_ed25519x",
            "id_dsax",
            "id_ecd",
        ] {
            assert!(!schluesseldatei(text.as_bytes()), "{text:?}");
        }
        // A name at the very end of the input and the end of an input that is too short for a name.
        assert!(schluesseldatei(b"id_ed25519"));
        assert!(!schluesseldatei(b"id_ed2551"));
        assert!(!schluesseldatei(b"id_dsa_"));
    }

    #[test]
    fn stufe_14_pfad_und_inhalt() {
        let d = [
            datei("deploy/server.key", b"BEISPIEL\n"),
            datei(
                "docs/betrieb.md",
                b"a\nDer Schluessel liegt unter /home/beispiel/.ssh/id_beispiel\n",
            ),
            datei("src/ok.rs", b"fn ok() {}\n"),
            datei("docs/w.md", b"x\ny\nsiehe backup/id_rsa\nund .ssh/id_rsa\n"),
            datei(
                "docs/id.pub",
                b"BEGIN PRIVATE ohne Striche\nkey.rs und schluessel.keyboard\n",
            ),
            datei("b.bin", b"\xff .ssh/id_rsa \xff"),
            datei("c.bin", b"\xff server.pem"),
            datei("d.bin", b"\xff nichts"),
        ];
        assert_eq!(
            stufe14(&d),
            [
                (0, None, Art::Schluesseldatei),
                (1, Some(2), Art::SshOrdner),
                (3, Some(3), Art::Schluesseldatei),
                (3, Some(4), Art::SshOrdner),
                (5, None, Art::SshOrdner),
                (6, None, Art::Schluesseldatei),
            ]
        );
        let f = schluesselpfade(&[(4, &d[1])]);
        assert_eq!(
            (
                f[0].stufe,
                f[0].aenderung,
                f[0].datei.as_deref(),
                f[0].eintrag,
                f[0].commit
            ),
            (
                Code::Schluesselpfad,
                Some(4),
                Some("docs/betrieb.md"),
                None,
                None
            )
        );
    }

    #[test]
    fn stufe_14_schluesseldatei_im_pfad_und_inhalt_gibt_zwei_funde() {
        let d = [datei("a/x.pem", b"ok\nb.key\n")];
        assert_eq!(
            stufe14(&d),
            [
                (0, None, Art::Schluesseldatei),
                (0, Some(2), Art::Schluesseldatei)
            ]
        );
    }

    #[test]
    fn stufe_14_ohne_geloeschte_ohne_inhalt_und_ohne_commits() {
        let weg = Datei {
            pfad: "a/x.pem".to_owned(),
            art: DateiArt::Geloescht,
            inhalt: None,
        };
        let leer = Datei {
            pfad: "a/y.pem".to_owned(),
            art: DateiArt::Geaendert,
            inhalt: None,
        };
        let f = schluesselpfade(&[(0, &weg), (1, &leer)]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].aenderung, Some(1));
        assert_eq!(f[0].zeile, None);
    }

    #[test]
    fn stuecke_sind_zeilen_oder_ganz() {
        assert_eq!(
            stuecke(b"a\nb"),
            vec![(Some(1), b"a".to_vec()), (Some(2), b"b".to_vec())]
        );
        assert_eq!(stuecke(b"a\n\xff"), vec![(None, b"a\n\xff".to_vec())]);
        assert_eq!(stuecke(b""), vec![(Some(1), Vec::new())]);
        // UTF-16 with a byte order mark is decoded into lines (little and big endian).
        assert_eq!(
            stuecke(b"\xff\xfea\x00\n\x00b\x00"),
            vec![(Some(1), b"a".to_vec()), (Some(2), b"b".to_vec())]
        );
        assert_eq!(
            stuecke(b"\xfe\xff\x00a\x00\n\x00b"),
            vec![(Some(1), b"a".to_vec()), (Some(2), b"b".to_vec())]
        );
    }

    #[test]
    fn namenszeichen() {
        for b in *b"aZ0_-" {
            assert!(ist_namenszeichen(b));
        }
        for b in [b'.', b'/', b' ', 0xe4] {
            assert!(!ist_namenszeichen(b));
        }
    }

    #[test]
    fn aws_kennung_mit_genau_16_zeichen() {
        for text in [
            concat!("AWS_ACCESS_KEY_ID=AKIA", "BEISPIEL12345678"),
            concat!("\"ASIA", "BEISPIEL12345678\""),
            concat!("AKIA", "BEISPIEL12345678"),
            concat!("key: AKIA", "BEISPIEL12345678 x"),
        ] {
            assert!(TOKEN.is_match(text.as_bytes()), "{text}");
        }
        for text in [
            concat!("AKIA", "BEISPIEL1234567"),
            concat!("AKIA", "BEISPIEL123456789"),
            concat!("XAKIA", "BEISPIEL12345678"),
            concat!("AKIA", "beispiel12345678"),
            concat!("AKIA", "BEISPIEL1234567_"),
            concat!("akia", "BEISPIEL12345678"),
        ] {
            assert!(!TOKEN.is_match(text.as_bytes()), "{text}");
        }
        // The old form with 20 characters after the prefix is no AWS key id any more.
        assert!(!TOKEN.is_match(concat!("AKIA", "BEISPIELBEISPIELBEIS").as_bytes()));
    }

    #[test]
    fn ssh_ordner_und_weitere_schluessel_im_pfad() {
        let d = [
            datei(".ssh/config", b"Host x\n"),
            datei("home/.ssh/authorized_keys", b"x\n"),
            datei("keys/id_ed25519_sk", b"x\n"),
            datei("keys/id_ecdsa_sk", b"x\n"),
            datei("keys/server.jks", b"x\n"),
            datei("keys/app.p8", b"x\n"),
            datei("a/.ssh/id_rsa", b"x\n"),
            datei("docs/ssh.md", b"x\n"),
            datei("keys/id_ed25519_sk.pub", b"x\n"),
        ];
        assert_eq!(
            stufe14(&d),
            [
                (0, None, Art::SshOrdner),
                (1, None, Art::SshOrdner),
                (2, None, Art::Schluesseldatei),
                (3, None, Art::Schluesseldatei),
                (4, None, Art::Schluesseldatei),
                (5, None, Art::Schluesseldatei),
                (6, None, Art::SshOrdner),
            ]
        );
    }

    #[test]
    fn utf16_mit_bom_wird_geprueft() {
        let utf16 = |text: &str, le: bool| -> Vec<u8> {
            let mut aus = if le {
                vec![0xff, 0xfe]
            } else {
                vec![0xfe, 0xff]
            };
            for e in text.encode_utf16() {
                aus.extend(if le { e.to_le_bytes() } else { e.to_be_bytes() });
            }
            aus
        };
        let text = concat!(
            "a\r\n-----",
            "BEGIN \
            PRIVATE KEY-----\r\nt = ghp_",
            "BEISPIELBEISPIELBEISPIEL\r\n"
        );
        for le in [true, false] {
            let d = [
                datei("a.txt", &utf16(text, le)),
                datei("b.txt", &utf16("cp ~/.ssh/a\r\n", le)),
            ];
            assert_eq!(
                stufe13(&d, &[]),
                [
                    (Some(0), None, Some(2), Art::PemKopf),
                    (Some(0), None, Some(3), Art::TokenPraefix)
                ],
                "{le}"
            );
            assert_eq!(stufe14(&d), [(1, Some(1), Art::SshOrdner)], "{le}");
        }
        // Without the mark the same bytes are no text: one piece, no line.
        let ohne: Vec<u8> = utf16(text, true)[2..].to_vec();
        assert_eq!(stufe13(&[datei("c.bin", &ohne)], &[]).len(), 0);
    }
}
