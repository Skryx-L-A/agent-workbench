//! The form of the call (section 2): exactly one of three calls is valid, every other one is `gate.aufruf`.

use std::ffi::{OsStr, OsString};

use crate::eingabe::Format;

/// The event of copilot that a call of `pruefe` decides about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    /// preToolUse (`--ereignis vor`), the only event of the format `wb`.
    Vor,
    /// postToolUse (`--ereignis nach`): no effect in the pilot.
    Nach,
    /// sessionStart (`--ereignis start`): no effect in the pilot.
    Start,
}

/// A valid call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aufruf {
    /// `--version`.
    Version,
    /// `pruefe --format <copilot|wb> --ereignis <vor|nach|start> [--regeln <pfad>]`.
    Pruefe {
        /// The format of input and output.
        format: Format,
        /// The event.
        art: Art,
        /// The rules file, when given.
        regeln: Option<OsString>,
    },
    /// `pruefen --harness copilot --ordner <pfad>`.
    Pruefen {
        /// The folder with the hook files.
        ordner: OsString,
    },
}

/// Reads the arguments after the name of the program. `None` is `gate.aufruf`.
#[must_use]
pub fn lesen(argumente: &[OsString]) -> Option<Aufruf> {
    let (erstes, rest) = argumente.split_first()?;
    match erstes.to_str()? {
        "--version" if rest.is_empty() => Some(Aufruf::Version),
        "pruefe" => {
            let [format, art, regeln] = optionen(rest, ["--format", "--ereignis", "--regeln"])?;
            let format = match format?.to_str()? {
                "copilot" => Format::Copilot,
                "wb" => Format::Wb,
                _ => return None,
            };
            let art = match art?.to_str()? {
                "vor" => Art::Vor,
                "nach" => Art::Nach,
                "start" => Art::Start,
                _ => return None,
            };
            if format == Format::Wb && art != Art::Vor {
                return None;
            }
            Some(Aufruf::Pruefe {
                format,
                art,
                regeln: regeln.map(OsStr::to_owned),
            })
        }
        "pruefen" => {
            let [harness, ordner] = optionen(rest, ["--harness", "--ordner"])?;
            if harness?.to_str()? != "copilot" {
                return None;
            }
            Some(Aufruf::Pruefen {
                ordner: ordner?.to_owned(),
            })
        }
        _ => None,
    }
}

/// Pairs of option and value in any order, each option at most once; `None` for an unknown option or a missing value.
fn optionen<'a, const N: usize>(
    rest: &'a [OsString],
    namen: [&str; N],
) -> Option<[Option<&'a OsStr>; N]> {
    let mut werte = [None; N];
    for paar in rest.chunks(2) {
        let [name, wert] = paar else {
            return None;
        };
        let stelle = namen.iter().position(|n| name.to_str() == Some(*n))?;
        if werte[stelle].replace(wert.as_os_str()).is_some() {
            return None;
        }
    }
    Some(werte)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(text: &str) -> Option<Aufruf> {
        let v: Vec<OsString> = if text.is_empty() {
            Vec::new()
        } else {
            text.split(' ').map(OsString::from).collect()
        };
        lesen(&v)
    }

    #[allow(clippy::unnecessary_wraps)]
    fn pruefe(format: Format, art: Art, regeln: Option<&str>) -> Option<Aufruf> {
        Some(Aufruf::Pruefe {
            format,
            art,
            regeln: regeln.map(OsString::from),
        })
    }

    #[test]
    fn gueltig() {
        assert_eq!(a("--version"), Some(Aufruf::Version));
        assert_eq!(
            a("pruefe --format copilot --ereignis vor"),
            pruefe(Format::Copilot, Art::Vor, None)
        );
        assert_eq!(
            a("pruefe --ereignis nach --format copilot"),
            pruefe(Format::Copilot, Art::Nach, None)
        );
        assert_eq!(
            a("pruefe --format copilot --ereignis start"),
            pruefe(Format::Copilot, Art::Start, None)
        );
        assert_eq!(
            a("pruefe --format wb --ereignis vor"),
            pruefe(Format::Wb, Art::Vor, None)
        );
        assert_eq!(
            a("pruefe --regeln /r --format wb --ereignis vor"),
            pruefe(Format::Wb, Art::Vor, Some("/r"))
        );
        assert_eq!(
            a("pruefe --format copilot --regeln --x --ereignis vor"),
            pruefe(Format::Copilot, Art::Vor, Some("--x"))
        );
        let ordner = Some(Aufruf::Pruefen {
            ordner: OsString::from("/o"),
        });
        assert_eq!(a("pruefen --harness copilot --ordner /o"), ordner);
        assert_eq!(a("pruefen --ordner /o --harness copilot"), ordner);
    }

    #[test]
    fn ungueltig() {
        for text in [
            "",
            "--version x",
            "--Version",
            "version",
            "pruefe",
            "pruefe --format copilot",
            "pruefe --ereignis vor",
            "pruefe --format copilot --ereignis",
            "pruefe --format copilot --ereignis vor --regeln",
            "pruefe --format copilot --ereignis vor x",
            "pruefe --format copilot --ereignis vor --regeln a --regeln b",
            "pruefe --format copilot --format copilot --ereignis vor",
            "pruefe --format copilot --ereignis vor --ereignis vor",
            "pruefe --format claude --ereignis vor",
            "pruefe --format copilot --ereignis davor",
            "pruefe --format wb --ereignis nach",
            "pruefe --format wb --ereignis start",
            "pruefe --format copilot --ereignis vor --ordner /o",
            "pruefe --format=copilot --ereignis vor",
            "pruefen",
            "pruefen --harness copilot",
            "pruefen --ordner /o",
            "pruefen --harness pi --ordner /o",
            "pruefen --harness opencode --ordner /o",
            "pruefen --harness copilot --ordner /o --ordner /p",
            "pruefen --harness copilot --ordner /o --regeln /r",
            "pruefen --harness copilot --ordner",
            "x --format copilot --ereignis vor",
        ] {
            assert_eq!(a(text), None, "{text}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn kein_unicode() {
        use std::os::unix::ffi::OsStringExt;
        let roh = OsString::from_vec(vec![0xff]);
        let mit = |v: &[&str], x: usize| -> Vec<OsString> {
            v.iter()
                .enumerate()
                .map(|(i, s)| {
                    if i == x {
                        roh.clone()
                    } else {
                        OsString::from(s)
                    }
                })
                .collect()
        };
        let teile = [
            "pruefe",
            "--format",
            "copilot",
            "--ereignis",
            "vor",
            "--regeln",
            "r",
        ];
        for x in 0..6 {
            assert_eq!(lesen(&mit(&teile, x)), None, "{x}");
        }
        assert_eq!(
            lesen(&mit(&teile, 6)),
            pruefe(Format::Copilot, Art::Vor, None).map(|_| Aufruf::Pruefe {
                format: Format::Copilot,
                art: Art::Vor,
                regeln: Some(roh.clone()),
            })
        );
        let p = ["pruefen", "--harness", "copilot", "--ordner", "o"];
        assert_eq!(lesen(&mit(&p, 2)), None);
        assert_eq!(
            lesen(&mit(&p, 4)),
            Some(Aufruf::Pruefen {
                ordner: roh.clone()
            })
        );
    }
}
