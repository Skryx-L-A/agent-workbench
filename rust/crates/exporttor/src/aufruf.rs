//! The call of the program (contract section 6.1): eight forms. Every option at most once, each with exactly one value, in any
//! order; only the switches `--hookpfad-setzen` and `--ohne-anker` of `einrichtung-umstellen` have no value. Anything else is
//! `et.aufruf`; the program then reads neither stdin nor a file.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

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
    /// `hook pre-receive --optionen <pfad> [--pflichten <pfad>] [--verbraucht <pfad>] [--zuordnung <pfad>] [--freigaben
    /// <ordner>]`: the gate on the git server (contract 13.8).
    HookPreReceive(PreReceiveAufruf),
    /// `push --hookordner <pfad> --repo <pfad> --url <url> --quelle <ref> --ziel <ref>` (contract 13.6).
    Push(PushAufruf),
    /// `einrichtung-pruefen --hookordner <pfad> --repo <pfad> --konto <kennung>`; under Windows also `--container <sid>`
    /// (contract 13.4).
    EinrichtungPruefen {
        /// The hook folder.
        hookordner: PathBuf,
        /// The repository.
        repo: PathBuf,
        /// The account of the agent.
        konto: OsString,
        /// The app container SID of the project, from the starter. Only Windows reads the option; elsewhere it is always
        /// `None`, and `--container` is an unknown option there.
        container: Option<OsString>,
    },
    /// `einrichtung-umstellen --hookordner <pfad> --repo <pfad> [--hookpfad-setzen [--ohne-anker]]` (contract 13.7).
    EinrichtungUmstellen(UmstellenAufruf),
}

/// The call of the command `einrichtung-umstellen` of a human (contract 13.7), after the rules of its call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UmstellenAufruf {
    /// The hook folder, an absolute path.
    pub hookordner: PathBuf,
    /// The checkout of the human, an absolute path.
    pub repo: PathBuf,
    /// The consent to write the `config` of the repository of the human.
    pub hookpfad_setzen: bool,
    /// The consent to `refs/agenten/<name>/` without the anchor; only together with `hookpfad_setzen`.
    pub ohne_anker: bool,
}

/// The call of the hook `pre-receive` on the git server (contract 13.8): the files the company keeps on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreReceiveAufruf {
    /// The options file of the repository.
    pub optionen: PathBuf,
    /// The duty file, when named.
    pub pflichten: Option<PathBuf>,
    /// The file with the used identifiers of approvals, when named.
    pub verbraucht: Option<PathBuf>,
    /// The mapping of the repositories by their stable id to URL, project and customer, when named.
    pub zuordnung: Option<PathBuf>,
    /// The folder in which the separate approval service keeps one file per approval, when named.
    pub freigaben: Option<PathBuf>,
}

/// The switches of `einrichtung-umstellen`, the options without a value: the consent, and its form without the anchor.
const SCHALTER: &str = "--hookpfad-setzen";
const OHNE_ANKER: &str = "--ohne-anker";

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
pub(crate) fn url_gueltig(s: &str) -> bool {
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
/// The options of `einrichtung-pruefen`: under Windows also `--container`, the app container SID of the project (contract 13.4,
/// decision of the owner of the contract, 14.12.2026). Elsewhere the option does not exist.
#[cfg(not(windows))]
const EINRICHTUNG: &[&str] = &["--hookordner", "--repo", "--konto"];
#[cfg(windows)]
const EINRICHTUNG: &[&str] = &["--hookordner", "--repo", "--konto", "--container"];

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

/// The arguments of the call when git starts the program itself as a hook (Windows, contract 13.3): the hook folder holds the
/// program as `pre-push.exe` and `pre-commit.exe`, git starts it under that name without a subcommand, and `hook <name>` goes
/// in front of the arguments of git. Any other name of the program, also in another case, changes nothing; a hook started that
/// way ends with `et.aufruf` (fail closed).
#[must_use]
pub fn mit_hookname(programm: Option<&OsStr>, args: Vec<OsString>) -> Vec<OsString> {
    let name = programm
        .and_then(|p| Path::new(p).file_name())
        .and_then(OsStr::to_str);
    let hook = match name {
        Some("pre-push.exe") => "pre-push",
        Some("pre-commit.exe") => "pre-commit",
        _ => return args,
    };
    ["hook", hook]
        .into_iter()
        .map(OsString::from)
        .chain(args)
        .collect()
}

/// The arguments after `hook`: `pre-commit`, `pre-push <remote> <url>` or `pre-receive` with its options.
fn hook_lesen(rest: &[OsString]) -> Option<Aufruf> {
    match rest {
        [art] if art == "pre-commit" => Some(Aufruf::HookPreCommit),
        [art, remote, url] if art == "pre-push" => Some(Aufruf::HookPrePush {
            remote: remote.clone(),
            url: url.clone(),
        }),
        [art, optionen_args @ ..] if art == "pre-receive" => {
            let mut w = optionen(
                optionen_args,
                &[
                    "--optionen",
                    "--pflichten",
                    "--verbraucht",
                    "--zuordnung",
                    "--freigaben",
                ],
            )?
            .into_iter();
            Some(Aufruf::HookPreReceive(PreReceiveAufruf {
                optionen: PathBuf::from(w.next()??),
                pflichten: w.next()?.map(PathBuf::from),
                verbraucht: w.next()?.map(PathBuf::from),
                zuordnung: w.next()?.map(PathBuf::from),
                freigaben: w.next()?.map(PathBuf::from),
            }))
        }
        _ => None,
    }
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
        "hook" => hook_lesen(rest),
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
            let mut w = optionen(rest, EINRICHTUNG)?.into_iter();
            Some(Aufruf::EinrichtungPruefen {
                hookordner: PathBuf::from(w.next()??),
                repo: PathBuf::from(w.next()??),
                konto: w.next()??,
                container: w.next().flatten(),
            })
        }
        "einrichtung-umstellen" => {
            let zahl = |s: &str| rest.iter().filter(|a| a.as_os_str() == s).count();
            let (schalter, ohne_anker) = (zahl(SCHALTER), zahl(OHNE_ANKER));
            if schalter > 1 || ohne_anker > schalter {
                return None;
            }
            let ohne: Vec<OsString> = rest
                .iter()
                .filter(|a| a.as_os_str() != SCHALTER && a.as_os_str() != OHNE_ANKER)
                .cloned()
                .collect();
            let mut w = optionen(&ohne, &["--hookordner", "--repo"])?.into_iter();
            let hookordner = PathBuf::from(w.next()??);
            let repo = PathBuf::from(w.next()??);
            (hookordner.is_absolute() && repo.is_absolute()).then_some(
                Aufruf::EinrichtungUmstellen(UmstellenAufruf {
                    hookordner,
                    repo,
                    hookpfad_setzen: schalter == 1,
                    ohne_anker: ohne_anker == 1,
                }),
            )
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

    /// The name git starts the hook with under Windows gives the subcommand; every other name leaves the arguments as they are.
    #[test]
    fn hookname_aus_dem_programm() {
        let mit = |programm: &str, args: &[&str]| mit_hookname(Some(OsStr::new(programm)), a(args));
        assert_eq!(
            mit("C:/ordner/hooks/pre-push.exe", &["origin", "u"]),
            a(&["hook", "pre-push", "origin", "u"])
        );
        assert_eq!(mit("pre-commit.exe", &[]), a(&["hook", "pre-commit"]));
        assert_eq!(
            lesen(&mit("/h/pre-commit.exe", &[])),
            Some(Aufruf::HookPreCommit)
        );
        // An argument that git never gives does not pass as another hook.
        assert_eq!(lesen(&mit("/h/pre-commit.exe", &["x"])), None);
        for name in [
            "/h/wb-export-tor",
            "/h/wb-export-tor.exe",
            "/h/pre-push",
            "/h/pre-commit",
            "/h/Pre-Push.exe",
            "/h/pre-push.exe.alt",
            "/pre-push.exe/wb-export-tor",
            "",
        ] {
            assert_eq!(mit(name, &["origin", "u"]), a(&["origin", "u"]), "{name}");
        }
        assert_eq!(mit_hookname(None, a(&["--version"])), a(&["--version"]));
    }

    #[test]
    fn pre_receive() {
        let voll = |o: &str, p: Option<&str>, v: Option<&str>, z: Option<&str>, f: Option<&str>| {
            Some(Aufruf::HookPreReceive(PreReceiveAufruf {
                optionen: PathBuf::from(o),
                pflichten: p.map(PathBuf::from),
                verbraucht: v.map(PathBuf::from),
                zuordnung: z.map(PathBuf::from),
                freigaben: f.map(PathBuf::from),
            }))
        };
        assert_eq!(
            lesen(&a(&["hook", "pre-receive", "--optionen", "o"])),
            voll("o", None, None, None, None)
        );
        assert_eq!(
            lesen(&a(&[
                "hook",
                "pre-receive",
                "--zuordnung",
                "z",
                "--freigaben",
                "f",
                "--verbraucht",
                "v",
                "--pflichten",
                "p",
                "--optionen",
                "o"
            ])),
            voll("o", Some("p"), Some("v"), Some("z"), Some("f"))
        );
        for args in [
            vec!["hook", "pre-receive"],
            vec!["hook", "pre-receive", "--pflichten", "p"],
            vec!["hook", "pre-receive", "--optionen"],
            vec!["hook", "pre-receive", "--optionen", "o", "--optionen", "o"],
            vec!["hook", "pre-receive", "--optionen", "o", "--seite", "push"],
            vec!["hook", "pre-receive", "--optionen", "o", "x"],
            vec!["hook", "Pre-Receive", "--optionen", "o"],
            vec!["hook", "post-receive", "--optionen", "o"],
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
                konto: OsString::from("k"),
                container: None,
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

    /// `--container` exists only under Windows (contract 13.4): elsewhere it is an unknown option, there it is read once.
    #[test]
    fn container_nur_unter_windows() {
        let mit = a(&[
            "einrichtung-pruefen",
            "--hookordner",
            "h",
            "--repo",
            "r",
            "--konto",
            "k",
            "--container",
            "c",
        ]);
        #[cfg(not(windows))]
        assert_eq!(lesen(&mit), None);
        #[cfg(windows)]
        {
            assert_eq!(
                lesen(&mit),
                Some(Aufruf::EinrichtungPruefen {
                    hookordner: PathBuf::from("h"),
                    repo: PathBuf::from("r"),
                    konto: OsString::from("k"),
                    container: Some(OsString::from("c")),
                })
            );
            let mut doppelt = mit.clone();
            doppelt.extend(a(&["--container", "c"]));
            assert_eq!(lesen(&doppelt), None);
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

    fn umstellen(hookpfad_setzen: bool, ohne_anker: bool) -> Aufruf {
        Aufruf::EinrichtungUmstellen(UmstellenAufruf {
            hookordner: PathBuf::from("/h"),
            repo: PathBuf::from("/r"),
            hookpfad_setzen,
            ohne_anker,
        })
    }

    #[test]
    fn umstellen_gueltig() {
        let u = "einrichtung-umstellen";
        assert_eq!(
            lesen(&a(&[u, "--hookordner", "/h", "--repo", "/r"])),
            Some(umstellen(false, false))
        );
        for args in [
            vec![u, "--hookordner", "/h", "--repo", "/r", SCHALTER],
            vec![u, SCHALTER, "--repo", "/r", "--hookordner", "/h"],
            vec![u, "--repo", "/r", SCHALTER, "--hookordner", "/h"],
        ] {
            assert_eq!(lesen(&a(&args)), Some(umstellen(true, false)), "{args:?}");
        }
        for args in [
            vec![
                u,
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                SCHALTER,
                OHNE_ANKER,
            ],
            vec![
                u,
                OHNE_ANKER,
                "--repo",
                "/r",
                SCHALTER,
                "--hookordner",
                "/h",
            ],
        ] {
            assert_eq!(lesen(&a(&args)), Some(umstellen(true, true)), "{args:?}");
        }
    }

    #[test]
    fn umstellen_ungueltig() {
        let u = "einrichtung-umstellen";
        for args in [
            vec![u],
            vec![u, "--repo", "/r"],
            vec![u, "--hookordner", "/h"],
            vec![u, "--hookordner", "h", "--repo", "/r"],
            vec![u, "--hookordner", "/h", "--repo", "r"],
            vec![u, "--hookordner", "/h", "--repo", "/r", SCHALTER, SCHALTER],
            vec![u, "--hookordner", "/h", "--repo", "/r", SCHALTER, "ja"],
            vec![u, "--hookordner", "/h", "--repo", "/r", "--repo", "/r"],
            vec![u, "--hookordner", "/h", "--repo", "/r", "--konto", "1"],
            vec![u, "--hookordner", "/h", "--repo", SCHALTER],
            vec![u, "--hookordner", "/h", "--repo", "/r", OHNE_ANKER],
            vec![u, "--hookordner", "/h", SCHALTER, "--repo", OHNE_ANKER],
            vec![
                u,
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                SCHALTER,
                OHNE_ANKER,
                OHNE_ANKER,
            ],
            vec![
                u,
                "--hookordner",
                "/h",
                "--repo",
                "/r",
                "--hookpfad-setzen=ja",
            ],
            vec![
                "Einrichtung-umstellen",
                "--hookordner",
                "/h",
                "--repo",
                "/r",
            ],
        ] {
            assert_eq!(lesen(&a(&args)), None, "{args:?}");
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
