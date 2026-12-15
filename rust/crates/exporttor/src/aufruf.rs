//! The call of the program (contract section 6.1): five forms. Every option at most once, each with exactly one value, in any
//! order. Anything else is `et.aufruf`; the program then reads neither stdin nor a file.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use crate::eingabe::Seite;
use crate::form::zweig_gueltig;
use crate::zielrepo::ssh_teile;

/// A valid call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aufruf {
    /// `--version`.
    Version,
    /// `pruefe --seite <push|export> --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>]`.
    Pruefe {
        /// The side of the input.
        seite: Seite,
        /// The options file.
        optionen: PathBuf,
        /// The duty file, when named.
        pflichten: Option<PathBuf>,
        /// The file with the used identifiers of approvals, when named.
        verbraucht: Option<PathBuf>,
    },
    /// `hook pre-push <remote-name> <remote-url>`.
    HookPrePush {
        /// The name of the remote.
        remote: OsString,
        /// The URL of the remote.
        url: OsString,
    },
    /// `hook pre-commit`: the check of A77 before a commit (contract 13.3); git hands the hook no argument.
    HookPreCommit,
    /// `push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>` (contract 13.6).
    Push(PushAufruf),
    /// `einrichtung-pruefen --hookordner <pfad> --repo <pfad> --konto <kennung>`.
    EinrichtungPruefen {
        /// The hook folder.
        hookordner: PathBuf,
        /// The repository.
        repo: PathBuf,
        /// The account of the agent.
        konto: OsString,
    },
}

/// The call of the command `push` of a human (contract 13.6), after the rules of its call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushAufruf {
    /// The hook folder, an absolute path.
    pub hookordner: PathBuf,
    /// The repository (work tree) of the agent, an absolute path.
    pub repo: PathBuf,
    /// The URL of the target: https or ssh.
    pub url: String,
    /// The name or hash to push: without `:`, not starting with `-`.
    pub quelle: String,
    /// The full name of the target ref: `refs/heads/<name>` or `refs/tags/<name>`.
    pub ziel: String,
}

/// `--quelle`: 1 to 255 bytes, no `:` (a path in a tree or a search for git), no `-` at the start (an option), no control
/// character and no blank.
fn quelle_gueltig(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && !s.starts_with('-')
        && !s.bytes().any(|c| c <= b' ' || c == 0x7f || c == b':')
}

/// `--ziel`: `refs/heads/<name>` or `refs/tags/<name>` with a name in the form of a branch name (contract 6.2, Z3).
fn ziel_gueltig(s: &str) -> bool {
    s.strip_prefix("refs/heads/")
        .or_else(|| s.strip_prefix("refs/tags/"))
        .is_some_and(zweig_gueltig)
}

/// `--url`: https or ssh in the long or the short form (contract 7, point 1), without control character, blank, `::` or a `-`
/// at the start.
fn url_gueltig(s: &str) -> bool {
    let https = s
        .get(..8)
        .is_some_and(|v| v.eq_ignore_ascii_case("https://"));
    !s.starts_with('-')
        && !s.contains("::")
        && !s.bytes().any(|c| c <= b' ' || c == 0x7f)
        && (https || ssh_teile(s).is_some())
}

/// The values of options in `args`, in the order of `namen`: each name exactly as written, at most once, one value each.
/// `None` for an unknown option, a double one, a missing value or a word that is no option.
fn optionen(args: &[OsString], namen: &[&str]) -> Option<Vec<Option<OsString>>> {
    let mut werte: Vec<Option<OsString>> = vec![None; namen.len()];
    let mut it = args.iter();
    while let Some(name) = it.next() {
        let pos = namen
            .iter()
            .position(|n| OsStr::new(n) == name.as_os_str())?;
        let wert = it.next()?;
        if werte[pos].replace(wert.clone()).is_some() {
            return None;
        }
    }
    Some(werte)
}

/// Reads the arguments after the name of the program.
#[must_use]
pub fn lesen(args: &[OsString]) -> Option<Aufruf> {
    let (erstes, rest) = args.split_first()?;
    match erstes.to_str()? {
        "--version" => rest.is_empty().then_some(Aufruf::Version),
        "pruefe" => {
            let mut w = optionen(
                rest,
                &["--seite", "--optionen", "--pflichten", "--verbraucht"],
            )?
            .into_iter();
            let seite = match w.next()??.to_str()? {
                "push" => Seite::Push,
                "export" => Seite::Export,
                _ => return None,
            };
            let optionen = PathBuf::from(w.next()??);
            Some(Aufruf::Pruefe {
                seite,
                optionen,
                pflichten: w.next()?.map(PathBuf::from),
                verbraucht: w.next()?.map(PathBuf::from),
            })
        }
        "hook" => match rest {
            [art] if art == "pre-commit" => Some(Aufruf::HookPreCommit),
            [art, remote, url] if art == "pre-push" => Some(Aufruf::HookPrePush {
                remote: remote.clone(),
                url: url.clone(),
            }),
            _ => None,
        },
        "push" => {
            let mut w = optionen(
                rest,
                &["--hookordner", "--repo", "--url", "--quelle", "--ziel"],
            )?
            .into_iter();
            let hookordner = PathBuf::from(w.next()??);
            let repo = PathBuf::from(w.next()??);
            let url = w.next()??.into_string().ok()?;
            let quelle = w.next()??.into_string().ok()?;
            let ziel = w.next()??.into_string().ok()?;
            let gut = hookordner.is_absolute()
                && repo.is_absolute()
                && url_gueltig(&url)
                && quelle_gueltig(&quelle)
                && ziel_gueltig(&ziel);
            gut.then_some(Aufruf::Push(PushAufruf {
                hookordner,
                repo,
                url,
                quelle,
                ziel,
            }))
        }
        "einrichtung-pruefen" => {
            let mut w = optionen(rest, &["--hookordner", "--repo", "--konto"])?.into_iter();
            Some(Aufruf::EinrichtungPruefen {
                hookordner: PathBuf::from(w.next()??),
                repo: PathBuf::from(w.next()??),
                konto: w.next()??,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(teile: &[&str]) -> Vec<OsString> {
        teile.iter().map(OsString::from).collect()
    }

    fn pruefe(
        seite: Seite,
        optionen: &str,
        pflichten: Option<&str>,
        verbraucht: Option<&str>,
    ) -> Aufruf {
        Aufruf::Pruefe {
            seite,
            optionen: PathBuf::from(optionen),
            pflichten: pflichten.map(PathBuf::from),
            verbraucht: verbraucht.map(PathBuf::from),
        }
    }

    #[test]
    fn version() {
        assert_eq!(lesen(&a(&["--version"])), Some(Aufruf::Version));
        assert_eq!(lesen(&a(&["--version", "x"])), None);
        assert_eq!(lesen(&a(&["--version", "--version"])), None);
        assert_eq!(lesen(&a(&["--Version"])), None);
    }

    #[test]
    fn pruefe_in_jeder_reihenfolge() {
        assert_eq!(
            lesen(&a(&["pruefe", "--seite", "push", "--optionen", "o.json"])),
            Some(pruefe(Seite::Push, "o.json", None, None))
        );
        assert_eq!(
            lesen(&a(&["pruefe", "--optionen", "o", "--seite", "export"])),
            Some(pruefe(Seite::Export, "o", None, None))
        );
        assert_eq!(
            lesen(&a(&[
                "pruefe",
                "--verbraucht",
                "v",
                "--pflichten",
                "p",
                "--optionen",
                "o",
                "--seite",
                "push"
            ])),
            Some(pruefe(Seite::Push, "o", Some("p"), Some("v")))
        );
        assert_eq!(
            lesen(&a(&[
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--pflichten",
                "p"
            ])),
            Some(pruefe(Seite::Push, "o", Some("p"), None))
        );
        assert_eq!(
            lesen(&a(&[
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--verbraucht",
                "v"
            ])),
            Some(pruefe(Seite::Push, "o", None, Some("v")))
        );
    }

    #[test]
    fn pruefe_ungueltig() {
        for args in [
            vec![],
            vec!["pruefe"],
            vec!["pruefe", "--seite", "zug", "--optionen", "o"],
            vec!["pruefe", "--seite", "Push", "--optionen", "o"],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--seite",
                "push",
                "--optionen",
                "o",
            ],
            vec!["pruefe", "--seite", "push"],
            vec!["pruefe", "--optionen", "o"],
            vec!["pruefe", "--seite", "push", "--optionen"],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--optionen",
                "o",
            ],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--pflichten",
                "p",
                "--pflichten",
                "p",
            ],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--verbraucht",
                "v",
                "--verbraucht",
                "v",
            ],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--unbekannt",
                "x",
            ],
            vec!["pruefe", "--seite", "push", "--optionen", "o", "x"],
            vec!["pruefe", "--seite=push", "--optionen", "o"],
            vec![
                "pruefe",
                "--seite",
                "push",
                "--optionen",
                "o",
                "--pflichten",
            ],
            vec!["Pruefe", "--seite", "push", "--optionen", "o"],
            vec!["--seite", "push", "--optionen", "o"],
            vec!["x"],
        ] {
            assert_eq!(lesen(&a(&args)), None, "{args:?}");
        }
    }

    #[test]
    fn hook_und_einrichtung() {
        assert_eq!(
            lesen(&a(&[
                "hook",
                "pre-push",
                "origin",
                "https://git.example.invalid/team/produkt.git"
            ])),
            Some(Aufruf::HookPrePush {
                remote: OsString::from("origin"),
                url: OsString::from("https://git.example.invalid/team/produkt.git")
            })
        );
        assert_eq!(
            lesen(&a(&["hook", "pre-commit"])),
            Some(Aufruf::HookPreCommit)
        );
        for args in [
            vec!["hook"],
            vec!["hook", "pre-push"],
            vec!["hook", "pre-push", "origin"],
            vec!["hook", "pre-push", "origin", "u", "x"],
            vec!["hook", "post-push", "origin", "u"],
            vec!["hook", "Pre-Push", "origin", "u"],
            vec!["hook", "pre-commit", "x"],
            vec!["hook", "Pre-Commit"],
            vec!["hook", "post-commit"],
            vec!["hook", "pre-commit", "origin", "u"],
        ] {
            assert_eq!(lesen(&a(&args)), None, "{args:?}");
        }
        assert_eq!(
            lesen(&a(&[
                "einrichtung-pruefen",
                "--konto",
                "k",
                "--repo",
                "r",
                "--hookordner",
                "h"
            ])),
            Some(Aufruf::EinrichtungPruefen {
                hookordner: PathBuf::from("h"),
                repo: PathBuf::from("r"),
                konto: OsString::from("k")
            })
        );
        for args in [
            vec!["einrichtung-pruefen"],
            vec!["einrichtung-pruefen", "--hookordner", "h", "--repo", "r"],
            vec!["einrichtung-pruefen", "--hookordner", "h", "--konto", "k"],
            vec!["einrichtung-pruefen", "--repo", "r", "--konto", "k"],
            vec![
                "einrichtung-pruefen",
                "--hookordner",
                "h",
                "--repo",
                "r",
                "--konto",
                "k",
                "--konto",
                "k",
            ],
            vec![
                "einrichtung-pruefen",
                "--hookordner",
                "h",
                "--repo",
                "r",
                "--konto",
                "k",
                "--x",
                "y",
            ],
        ] {
            assert_eq!(lesen(&a(&args)), None, "{args:?}");
        }
    }

    fn push_args(url: &str, quelle: &str, ziel: &str) -> Vec<OsString> {
        a(&[
            "push",
            "--hookordner",
            "/h",
            "--repo",
            "/r",
            "--url",
            url,
            "--quelle",
            quelle,
            "--ziel",
            ziel,
        ])
    }

    fn push_aufruf(url: &str, quelle: &str, ziel: &str) -> Aufruf {
        Aufruf::Push(PushAufruf {
            hookordner: PathBuf::from("/h"),
            repo: PathBuf::from("/r"),
            url: url.to_owned(),
            quelle: quelle.to_owned(),
            ziel: ziel.to_owned(),
        })
    }

    #[test]
    fn push_gueltig() {
        let ssh = concat!("git", "@h.example:team/x.git");
        for (url, quelle, ziel) in [
            ("https://h.example/x.git", "HEAD", "refs/heads/main"),
            ("HTTPS://h.example/x.git", "feature/x", "refs/tags/v1"),
            ("ssh://h.example/x.git", "0123abc", "refs/heads/f\u{e4}hre"),
            (ssh, "HEAD~2", "refs/heads/a/b"),
            ("https://h.example/x.git", &"q".repeat(255), "refs/heads/x"),
        ] {
            assert_eq!(
                lesen(&push_args(url, quelle, ziel)),
                Some(push_aufruf(url, quelle, ziel)),
                "{url} {quelle} {ziel}"
            );
        }
        // Any order of the options.
        let args = a(&[
            "push",
            "--ziel",
            "refs/heads/x",
            "--quelle",
            "HEAD",
            "--url",
            "https://h.example/x",
            "--repo",
            "/r",
            "--hookordner",
            "/h",
        ]);
        assert_eq!(
            lesen(&args),
            Some(push_aufruf("https://h.example/x", "HEAD", "refs/heads/x"))
        );
    }

    #[test]
    fn push_ungueltig() {
        let gut = ("https://h.example/x.git", "HEAD", "refs/heads/x");
        for (url, quelle, ziel) in [
            (gut.0, "HEAD:datei", gut.2),
            (gut.0, ":/suche", gut.2),
            (gut.0, "-x", gut.2),
            (gut.0, "--all", gut.2),
            (gut.0, "", gut.2),
            (gut.0, "a b", gut.2),
            (gut.0, "a\tb", gut.2),
            (gut.0, "a\u{7f}", gut.2),
            (gut.0, &"q".repeat(256), gut.2),
            (gut.0, gut.1, "main"),
            (gut.0, gut.1, "refs/heads/"),
            (gut.0, gut.1, "refs/heads/a..b"),
            (gut.0, gut.1, "refs/remotes/origin/x"),
            (gut.0, gut.1, "refs/heads/refs/x"),
            (gut.0, gut.1, "heads/x"),
            ("file:///srv/x.git", gut.1, gut.2),
            ("/srv/x.git", gut.1, gut.2),
            ("git://h.example/x.git", gut.1, gut.2),
            ("http://h.example/x.git", gut.1, gut.2),
            ("ext::sh -c x", gut.1, gut.2),
            ("ext::x", gut.1, gut.2),
            ("-oProxyCommand=x:y", gut.1, gut.2),
            ("https://h.example/x y", gut.1, gut.2),
            ("https://h.example/x\n", gut.1, gut.2),
            ("", gut.1, gut.2),
        ] {
            assert_eq!(
                lesen(&push_args(url, quelle, ziel)),
                None,
                "{url} {quelle} {ziel}"
            );
        }
    }

    #[test]
    fn push_unvollstaendig() {
        let gut = ("https://h.example/x.git", "HEAD", "refs/heads/x");
        for args in [
            a(&[
                "push",
                "--hookordner",
                "h",
                "--repo",
                "/r",
                "--url",
                gut.0,
                "--quelle",
                gut.1,
                "--ziel",
                gut.2,
            ]),
            a(&[
                "push",
                "--hookordner",
                "/h",
                "--repo",
                "r",
                "--url",
                gut.0,
                "--quelle",
                gut.1,
                "--ziel",
                gut.2,
            ]),
            a(&[
                "push",
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                "--url",
                gut.0,
                "--quelle",
                gut.1,
            ]),
            a(&[
                "push",
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                "--url",
                gut.0,
                "--quelle",
                gut.1,
                "--ziel",
                gut.2,
                "--ziel",
                gut.2,
            ]),
            a(&[
                "push",
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                "--url",
                gut.0,
                "--quelle",
                gut.1,
                "--ziel",
                gut.2,
                "--konto",
                "1",
            ]),
            a(&["push"]),
        ] {
            assert_eq!(lesen(&args), None, "{args:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn nicht_utf8() {
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![0x66, 0xff]);
        assert_eq!(lesen(std::slice::from_ref(&bad)), None);
        // A value may be any bytes: a path.
        let args = [
            OsString::from("pruefe"),
            OsString::from("--seite"),
            OsString::from("push"),
            OsString::from("--optionen"),
            bad.clone(),
        ];
        assert_eq!(
            lesen(&args),
            Some(Aufruf::Pruefe {
                seite: Seite::Push,
                optionen: PathBuf::from(bad),
                pflichten: None,
                verbraucht: None
            })
        );
    }
}
