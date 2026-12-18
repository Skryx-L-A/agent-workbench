//! The short enclosure for git under Windows (contract windows-einschluss, addendum "Eigener Git-Ordner des Agenten", "Stand des
//! Baus"). Under Unix one shell script runs in it (`crate::git_holen`, the two scripts); the enclosure of Windows has no shell that
//! git runs with, so each git call of the script is one run of the starter. The meaning, the exit codes and the lines on standard
//! error are those of the scripts. No call of the system is here: the run comes in as a function, so the order is tested with the
//! real git on every system where it lies.

use crate::git_holen::{BUENDEL, FUNDE_MAX, GITLINK, GITLINK_DA, KurzEnde, LEER, PRUEFEN};

/// The fault of the script for the bundle.
const BUENDEL_FEHLER: i32 = 41;

/// The fault of the script of the check.
const PRUEF_FEHLER: i32 = 43;

/// The most bytes of standard error of a run, and of standard output where nothing is expected (`fsck`, `bundle create`).
pub const FEHLER_MAX: u64 = 64 * 1024;

/// The most bytes of standard output of `rev-list --count`.
pub const ZAHL_MAX: u64 = 64;

/// The most bytes of one line of `ls-files -s`, the line end included.
pub const ZEILE_MAX: u64 = 64 * 1024;

/// How standard output of a run is read (decision of the orchestrator, 16.12.2026). The agent decides what git writes, so the host
/// keeps only what the job needs. A stream beyond its limit refuses the run as one that did not end; it is never cut and taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ausgabe {
    /// At most this many bytes.
    Hoechstens(u64),
    /// `ls-files -s` piece by piece: only the lines with mode 160000 are kept, at most `FUNDE_MAX`, each line at most
    /// [`ZEILE_MAX`] bytes.
    Gitlinks,
}

/// Reads `quelle` to its end as `art` says; `None` when it is longer than its limit or cannot be read.
pub fn lesen(quelle: impl std::io::Read, art: Ausgabe) -> Option<Vec<u8>> {
    use std::io::{BufRead, Read};
    match art {
        Ausgabe::Hoechstens(max) => {
            let mut b = Vec::new();
            quelle.take(max + 1).read_to_end(&mut b).ok()?;
            (u64::try_from(b.len()).ok()? <= max).then_some(b)
        }
        Ausgabe::Gitlinks => {
            let mut r = std::io::BufReader::new(quelle);
            let (mut behalten, mut zahl) = (Vec::new(), 0);
            loop {
                let mut zeile = Vec::new();
                let n = (&mut r)
                    .take(ZEILE_MAX + 1)
                    .read_until(b'\n', &mut zeile)
                    .ok()?;
                if n == 0 {
                    return Some(behalten);
                }
                if u64::try_from(n).ok()? > ZEILE_MAX {
                    return None;
                }
                // every gitlink refuses; past the most findings one more line adds nothing to the answer
                if zeile.starts_with(b"160000 ") && zahl < FUNDE_MAX {
                    behalten.extend_from_slice(&zeile);
                    zahl += 1;
                }
            }
        }
    }
}

/// One run of git in the enclosure with its end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lauf {
    /// The exit code, the one of the starter when it refused.
    pub code: Option<i32>,
    /// Standard output.
    pub aus: Vec<u8>,
    /// Standard error.
    pub fehler: Vec<u8>,
}

/// Runs git with the arguments in the working folder of the agent and reads standard output as the [`Ausgabe`] says, standard error
/// with at most [`FEHLER_MAX`]; `None` when it did not start, ran out of time or a stream went beyond its limit.
pub type Git<'a> = dyn FnMut(&[&str], Ausgabe) -> Option<Lauf> + 'a;

/// The job `argv` of `crate::git_holen`, `sh -c <script> <name> <working folder> …`: by its name the check, or the bundle with its
/// path and the base. An end as the script gives it; `None` for a run without an end and for another form.
pub fn fahren(argv: &[String], git: &mut Git) -> KurzEnde {
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    match argv.as_slice() {
        [_, "-c", _, PRUEFEN, _] => pruefen(git),
        [_, "-c", _, BUENDEL, _, ziel, basis] => buendeln(git, ziel, basis),
        _ => None,
    }
}

/// No gitlink in the index, and every object is there.
fn pruefen(git: &mut Git) -> KurzEnde {
    let index = git(&["ls-files", "-s"], Ausgabe::Gitlinks)?;
    if index.code != Some(0) {
        // the refusal of the starter keeps its line
        return Some((Some(PRUEF_FEHLER), index.fehler));
    }
    let funde = gitlinks(&index.aus);
    if !funde.is_empty() {
        return Some((Some(GITLINK_DA), funde));
    }
    let objekte = git(
        &[
            "fsck",
            "--connectivity-only",
            "--no-dangling",
            "--no-progress",
        ],
        Ausgabe::Hoechstens(FEHLER_MAX),
    )?;
    let code = if objekte.code == Some(0) {
        0
    } else {
        PRUEF_FEHLER
    };
    Some((Some(code), objekte.fehler))
}

/// The gitlinks of the index, then the bundle `ziel` of all branches without the history of `basis` (all of it when it is empty).
fn buendeln(git: &mut Git, ziel: &str, basis: &str) -> KurzEnde {
    let mut fehler = gitlinks(&git(&["ls-files", "-s"], Ausgabe::Gitlinks)?.aus);
    let auswahl: &[&str] = if basis.is_empty() {
        &["--branches"]
    } else {
        &["--branches", "--not", basis]
    };
    let mut args = vec!["rev-list", "--count"];
    args.extend(auswahl);
    let zahl = git(&args, Ausgabe::Hoechstens(ZAHL_MAX))?;
    fehler.extend(zahl.fehler);
    let neu = std::str::from_utf8(&zahl.aus)
        .ok()
        .and_then(|t| t.trim_end().parse::<u64>().ok());
    let code = match (zahl.code, neu) {
        (Some(0), Some(0)) => LEER,
        (Some(0), Some(_)) => {
            let mut args = vec!["bundle", "create", "-q", ziel];
            args.extend(auswahl);
            let buendel = git(&args, Ausgabe::Hoechstens(FEHLER_MAX))?;
            fehler.extend(buendel.fehler);
            if buendel.code == Some(0) {
                0
            } else {
                BUENDEL_FEHLER
            }
        }
        _ => BUENDEL_FEHLER,
    };
    Some((Some(code), fehler))
}

/// One line with [`GITLINK`] for each entry with mode 160000 of `git ls-files -s`.
fn gitlinks(index: &[u8]) -> Vec<u8> {
    let mut zeilen = Vec::new();
    for z in index
        .split(|b| *b == b'\n')
        .filter(|z| z.starts_with(b"160000 "))
        .take(FUNDE_MAX)
    {
        if let Some(i) = z.iter().position(|b| *b == b'\t') {
            zeilen.extend_from_slice(GITLINK.as_bytes());
            zeilen.extend_from_slice(&z[i + 1..]);
            zeilen.push(b'\n');
        }
    }
    zeilen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texte(w: &[&str]) -> Vec<String> {
        w.iter().map(|s| (*s).to_owned()).collect()
    }

    /// The argv as `crate::git_holen` makes it.
    fn argv(w: &[&str]) -> Vec<String> {
        texte(&[&["sh", "-c", "skript"], w].concat())
    }

    #[allow(
        clippy::unnecessary_wraps,
        reason = "an answer of the stand-in, as the call gives it"
    )]
    fn gut(aus: &str) -> Option<Lauf> {
        Some(Lauf {
            code: Some(0),
            aus: aus.into(),
            fehler: Vec::new(),
        })
    }

    #[allow(
        clippy::unnecessary_wraps,
        reason = "an answer of the stand-in, as the call gives it"
    )]
    fn schlecht(code: i32, fehler: &str) -> Option<Lauf> {
        Some(Lauf {
            code: Some(code),
            aus: Vec::new(),
            fehler: fehler.into(),
        })
    }

    /// Runs `argv` with the fixed `antworten`: the end and the calls.
    fn fahrt(w: &[&str], antworten: Vec<Option<Lauf>>) -> (KurzEnde, Vec<String>) {
        let mut rest = antworten.into_iter();
        let mut spur = Vec::new();
        let ende = fahren(&argv(w), &mut |a, _| {
            spur.push(a.join(" "));
            rest.next().expect("an answer for each call")
        });
        assert_eq!(rest.next(), None, "every answer is used");
        (ende, spur)
    }

    const INDEX: &str = "100644 aa 0\ta\n160000 bb 0\tinnen/eins\n160000 cc 2\tzwei worte\n";

    #[test]
    fn the_check_runs_two_calls_and_names_the_gitlinks() {
        let p = [PRUEFEN, r"C:\a"];
        let fsck = "fsck --connectivity-only --no-dangling --no-progress";
        assert_eq!(
            fahrt(&p, vec![gut("100644 aa 0\ta\n"), gut("")]),
            (Some((Some(0), vec![])), texte(&["ls-files -s", fsck]))
        );
        let (ende, spur) = fahrt(&p, vec![gut(INDEX)]);
        let zeilen = b"lauf-gitlink innen/eins\nlauf-gitlink zwei worte\n".to_vec();
        assert_eq!((ende, spur.len()), (Some((Some(44), zeilen)), 1));
        // a missing object, and a refusal of the starter with its line
        let (ende, _) = fahrt(&p, vec![gut(""), schlecht(2, "missing blob")]);
        assert_eq!(ende, Some((Some(43), b"missing blob".to_vec())));
        let zu = "lauf.einschluss_fehlt: x";
        let (ende, _) = fahrt(&p, vec![schlecht(69, zu)]);
        assert_eq!(ende, Some((Some(43), zu.into())));
    }

    #[test]
    fn the_bundle_is_made_only_with_new_commits() {
        let b = [BUENDEL, r"C:\a", r"C:\z\x.bundle", "abc"];
        let (ende, spur) = fahrt(&b, vec![gut(INDEX), gut("3\n"), gut("")]);
        let zeilen = b"lauf-gitlink innen/eins\nlauf-gitlink zwei worte\n".to_vec();
        assert_eq!(ende, Some((Some(0), zeilen)));
        assert_eq!(
            spur,
            texte(&[
                "ls-files -s",
                "rev-list --count --branches --not abc",
                r"bundle create -q C:\z\x.bundle --branches --not abc",
            ])
        );
        // without a base the whole history; nothing new is 42 and makes no file
        let ganz = [BUENDEL, r"C:\a", r"C:\z\x.bundle", ""];
        let (ende, spur) = fahrt(&ganz, vec![gut(""), gut("0\n")]);
        assert_eq!(ende, Some((Some(42), vec![])));
        assert_eq!(spur[1], "rev-list --count --branches");
        for antworten in [
            vec![gut(""), schlecht(128, "x")],
            vec![gut(""), gut("viele\n")],
            vec![gut(""), gut("1\n"), schlecht(128, "x")],
        ] {
            let (ende, _) = fahrt(&b, antworten);
            assert_eq!(ende.expect("an end").0, Some(41));
        }
    }

    #[test]
    fn a_run_without_an_end_and_another_form_have_none() {
        let b = [BUENDEL, r"C:\a", r"C:\z\x.bundle", "abc"];
        for antworten in [
            vec![None],
            vec![gut(""), None],
            vec![gut(""), gut("1"), None],
        ] {
            assert_eq!(fahrt(&b, antworten).0, None);
        }
        assert_eq!(fahrt(&[PRUEFEN, r"C:\a"], vec![None]).0, None);
        assert_eq!(fahrt(&[PRUEFEN, r"C:\a"], vec![gut(""), None]).0, None);
        for w in [&[][..], &[PRUEFEN], &[BUENDEL, "a"], &["x", "a"]] {
            assert_eq!(fahrt(w, vec![]).0, None, "{w:?}");
        }
        for w in [&[PRUEFEN, "a"][..], &["sh", "x", "y", PRUEFEN, "a"]] {
            assert_eq!(fahren(&texte(w), &mut |_, _| gut("")), None, "{w:?}");
        }
    }

    /// H15: each call reads its output with its own limit; the index only for its gitlinks.
    #[test]
    fn each_call_reads_its_output_with_its_limit() {
        let mut arten = Vec::new();
        let b = argv(&[BUENDEL, r"C:\a", r"C:\z\x.bundle", "abc"]);
        let ende = fahren(&b, &mut |a, art| {
            arten.push((a[0].to_owned(), art));
            gut(if a[0] == "rev-list" { "1\n" } else { "" })
        });
        assert_eq!(ende, Some((Some(0), vec![])));
        let p = argv(&[PRUEFEN, r"C:\a"]);
        assert!(
            fahren(&p, &mut |a, art| {
                arten.push((a[0].to_owned(), art));
                gut("")
            })
            .is_some()
        );
        let soll = [
            ("ls-files", Ausgabe::Gitlinks),
            ("rev-list", Ausgabe::Hoechstens(ZAHL_MAX)),
            ("bundle", Ausgabe::Hoechstens(FEHLER_MAX)),
            ("ls-files", Ausgabe::Gitlinks),
            ("fsck", Ausgabe::Hoechstens(FEHLER_MAX)),
        ]
        .map(|(n, a)| (n.to_owned(), a));
        assert_eq!(arten, soll);
        assert_eq!((FEHLER_MAX, ZAHL_MAX, ZEILE_MAX), (65_536, 64, 65_536));
    }

    /// H15: up to the limit a stream is taken whole, one byte more refuses it; it is never cut and taken.
    #[test]
    fn a_stream_beyond_its_limit_is_refused_never_cut() {
        let h = Ausgabe::Hoechstens(ZAHL_MAX);
        let genau = vec![b'7'; 64];
        assert_eq!(lesen(&genau[..], h), Some(genau.clone()));
        assert_eq!(lesen(&[b'7'; 65][..], h), None);
        assert_eq!(lesen(&b""[..], h), Some(vec![]));
        let f = Ausgabe::Hoechstens(FEHLER_MAX);
        assert!(lesen(&vec![b'x'; 65_536][..], f).is_some());
        assert_eq!(lesen(&vec![b'x'; 65_537][..], f), None);
    }

    /// H15: the index keeps only its gitlinks, also when it is far larger than any limit of a stream; a line beyond [`ZEILE_MAX`]
    /// refuses the run, and past [`FUNDE_MAX`] no more lines are kept.
    #[test]
    fn the_index_keeps_only_its_gitlinks_piece_by_piece() {
        assert_eq!(
            lesen(INDEX.as_bytes(), Ausgabe::Gitlinks),
            Some(b"160000 bb 0\tinnen/eins\n160000 cc 2\tzwei worte\n".to_vec())
        );
        // 4 MiB of plain entries and one gitlink at the end, without a last line end
        let mut gross = "100644 aa 0\tdatei\n".repeat(240_000).into_bytes();
        gross.extend_from_slice(b"160000 dd 0\tganz/unten");
        assert!(gross.len() > 4 * 1024 * 1024);
        assert_eq!(
            lesen(&gross[..], Ausgabe::Gitlinks),
            Some(b"160000 dd 0\tganz/unten".to_vec())
        );
        // a line of exactly the limit is taken, one byte more refuses
        let mut lang = b"100644 aa 0\t".to_vec();
        lang.resize(65_535, b'n');
        lang.push(b'\n');
        assert_eq!(lesen(&lang[..], Ausgabe::Gitlinks), Some(vec![]));
        let mut zu_lang = lang.clone();
        zu_lang.insert(20, b'n');
        assert_eq!(lesen(&zu_lang[..], Ausgabe::Gitlinks), None);
        // many gitlinks: the first FUNDE_MAX
        let viele = "160000 ee 0\tg\n".repeat(FUNDE_MAX + 5);
        let behalten = lesen(viele.as_bytes(), Ausgabe::Gitlinks).expect("read");
        assert_eq!(
            behalten
                .split(|b| *b == b'\n')
                .filter(|z| !z.is_empty())
                .count(),
            FUNDE_MAX
        );
    }

    /// The same end as the shell script of Unix, with the real git: new commits, none, and a missing object.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_calls_end_like_the_script_of_unix() {
        use crate::git_ordner::GIT;
        use std::process::Command;
        let o = crate::testhilfe::Ordner::neu("git-kurz");
        let repo = o.0.join("repo");
        // the streams with the limits of the host
        let mut git = |args: &[&str], art: Ausgabe| {
            let a = Command::new(GIT)
                .env_clear()
                .envs(crate::git_ordner::UMGEBUNG)
                .envs([
                    ("GIT_AUTHOR_NAME", "a"),
                    ("GIT_AUTHOR_EMAIL", "a@example.com"),
                    ("GIT_COMMITTER_NAME", "a"),
                    ("GIT_COMMITTER_EMAIL", "a@example.com"),
                ])
                .current_dir(if repo.exists() { &repo } else { &o.0 })
                .args(args)
                .output()
                .ok()?;
            Some(Lauf {
                code: a.status.code(),
                aus: lesen(&a.stdout[..], art)?,
                fehler: lesen(&a.stderr[..], Ausgabe::Hoechstens(FEHLER_MAX))?,
            })
        };
        let grenze = Ausgabe::Hoechstens(FEHLER_MAX);
        git(&["init", "-q", "-b", "main", "repo"], grenze).expect("init");
        git(&["commit", "-q", "--allow-empty", "-m", "eins"], grenze).expect("commit");
        let basis = String::from_utf8(git(&["rev-parse", "HEAD"], grenze).expect("hash").aus)
            .expect("text")
            .trim_end()
            .to_owned();
        let ziel = o.0.join("x.bundle");
        let b = argv(&[BUENDEL, "repo", ziel.to_str().expect("text"), &basis]);
        let p = argv(&[PRUEFEN, "repo"]);
        assert_eq!(fahren(&b, &mut git).expect("end").0, Some(42));
        assert!(!ziel.exists());
        git(&["commit", "-q", "--allow-empty", "-m", "zwei"], grenze).expect("commit");
        assert_eq!(fahren(&b, &mut git).expect("end").0, Some(0));
        assert!(ziel.is_file());
        assert_eq!(fahren(&p, &mut git).expect("end").0, Some(0));
        let (kopf, rest) = basis.split_at(2);
        std::fs::remove_file(o.0.join("repo/.git/objects").join(kopf).join(rest)).expect("object");
        assert_eq!(fahren(&p, &mut git).expect("end").0, Some(43));
    }
}
