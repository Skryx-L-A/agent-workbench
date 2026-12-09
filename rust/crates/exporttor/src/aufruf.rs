//! The call of the program (contract section 6.1): four forms. Every option at most once, each with exactly one value, in any
//! order. Anything else is `et.aufruf`; the program then reads neither stdin nor a file.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use crate::eingabe::Seite;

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
            [art, remote, url] if art == "pre-push" => Some(Aufruf::HookPrePush {
                remote: remote.clone(),
                url: url.clone(),
            }),
            _ => None,
        },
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
        for args in [
            vec!["hook"],
            vec!["hook", "pre-push"],
            vec!["hook", "pre-push", "origin"],
            vec!["hook", "pre-push", "origin", "u", "x"],
            vec!["hook", "post-push", "origin", "u"],
            vec!["hook", "Pre-Push", "origin", "u"],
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
