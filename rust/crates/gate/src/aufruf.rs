//! The form of the call (section 2): exactly one of the calls of the table is valid, every other one is `gate.aufruf`.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path};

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
    /// `pruefe --format <copilot|wb> --ereignis <vor|nach|start> [--regeln <pfad>] [--melden <ort>]`.
    Pruefe {
        /// The format of input and output.
        format: Format,
        /// The event.
        art: Art,
        /// The rules file, when given.
        regeln: Option<OsString>,
        /// The place of the report channel (section 15.3), when given.
        melden: Option<String>,
    },
    /// `pruefen --harness copilot --ordner <pfad> [--melden <ort>]`.
    Pruefen {
        /// The folder with the hook files.
        ordner: OsString,
        /// The place every hook entry must name with `--melden` (section 7), when given.
        melden: Option<String>,
    },
    /// `pruefen --harness pi --huelle <pfad>` (section 7a).
    PruefenPi {
        /// The shell of pi: an absolute path without a part `..`.
        huelle: OsString,
    },
    /// `pruefen --harness opencode --konfig <pfad>` (section 7a).
    PruefenOpencode {
        /// The system configuration of opencode.
        konfig: OsString,
    },
}

/// Reads the arguments after the name of the program. `None` is `gate.aufruf`.
#[must_use]
pub fn lesen(argumente: &[OsString]) -> Option<Aufruf> {
    let (erstes, rest) = argumente.split_first()?;
    match erstes.to_str()? {
        "--version" if rest.is_empty() => Some(Aufruf::Version),
        "pruefe" => {
            let [format, art, regeln, melden] =
                optionen(rest, ["--format", "--ereignis", "--regeln", "--melden"])?;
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
                melden: match melden {
                    Some(wert) => Some(ort(wert)?),
                    None => None,
                },
            })
        }
        "pruefen" => {
            let [harness, ordner, melden, huelle, konfig] = optionen(
                rest,
                ["--harness", "--ordner", "--melden", "--huelle", "--konfig"],
            )?;
            // `--melden` belongs to copilot only: the shells of pi and opencode call the gate without it until after the
            // pilot (OPEN 14 (c), section 8), so with pi or opencode it is `gate.aufruf` (section 7a).
            match (harness?.to_str()?, ordner, melden, huelle, konfig) {
                ("copilot", Some(ordner), melden, None, None) => Some(Aufruf::Pruefen {
                    ordner: ordner.to_owned(),
                    melden: match melden {
                        Some(wert) => Some(ort(wert)?),
                        None => None,
                    },
                }),
                ("pi", None, None, Some(huelle), None) if fest(huelle) => Some(Aufruf::PruefenPi {
                    huelle: huelle.to_owned(),
                }),
                ("opencode", None, None, None, Some(konfig)) => Some(Aufruf::PruefenOpencode {
                    konfig: konfig.to_owned(),
                }),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether the shell of pi is named by an absolute path without a part `..`: the place of the gate hangs on it (section 7a).
fn fest(pfad: &OsStr) -> bool {
    let pfad = Path::new(pfad);
    pfad.is_absolute() && !pfad.components().any(|c| c == Component::ParentDir)
}

/// The value of `--melden` (section 2): a text of 2 to 100 bytes that starts with `/`; every other value is `None`, that is
/// `gate.aufruf`.
fn ort(wert: &OsStr) -> Option<String> {
    let text = wert.to_str()?;
    (text.starts_with('/') && (ORT_MIN..=ORT_MAX).contains(&text.len())).then(|| text.to_owned())
}

/// The shortest place of `--melden`: `/` and one more byte.
const ORT_MIN: usize = 2;

/// The longest place of `--melden`, the bound of `sun_path` as in contract `dienst`, section 18.
pub const ORT_MAX: usize = 100;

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
            melden: None,
        })
    }

    /// An absolute path of this system: as given under Unix, on the drive `C:` under Windows.
    fn absolut(p: &str) -> String {
        if cfg!(windows) {
            format!("C:{}", p.replace('/', "\\"))
        } else {
            p.to_owned()
        }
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
            melden: None,
        });
        assert_eq!(a("pruefen --harness copilot --ordner /o"), ordner);
        assert_eq!(a("pruefen --ordner /o --harness copilot"), ordner);
        for p in ["/h/wb-gate.js", "/h/./x.js", "/h..x/..x"] {
            let p = absolut(p);
            let soll = Some(Aufruf::PruefenPi {
                huelle: OsString::from(&p),
            });
            assert_eq!(a(&format!("pruefen --harness pi --huelle {p}")), soll);
            assert_eq!(a(&format!("pruefen --huelle {p} --harness pi")), soll);
        }
        let mit_punkten = absolut("/h/../h.js");
        assert_eq!(
            a(&format!("pruefen --harness pi --huelle {mit_punkten}")),
            None
        );
        let opencode = Some(Aufruf::PruefenOpencode {
            konfig: OsString::from("k.json"),
        });
        assert_eq!(a("pruefen --harness opencode --konfig k.json"), opencode);
        assert_eq!(a("pruefen --konfig k.json --harness opencode"), opencode);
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
            "pruefe --format copilot --ereignis vor --melden",
            "pruefe --format copilot --ereignis vor --melden gate.sock",
            "pruefe --format copilot --ereignis vor --melden /",
            "pruefe --format copilot --ereignis vor --melden /a --melden /a",
            "pruefe --format wb --ereignis nach --melden /a",
            "--version --melden /a",
            "pruefen --harness copilot --ordner /o --melden x",
            "pruefen --harness copilot --ordner /o --melden /a --melden /a",
            "pruefen",
            "pruefen --harness copilot",
            "pruefen --ordner /o",
            "pruefen --harness pi --ordner /o",
            "pruefen --harness opencode --ordner /o",
            "pruefen --harness pi",
            "pruefen --harness opencode",
            "pruefen --harness pi --huelle h.js",
            "pruefen --harness pi --huelle /h/../h.js",
            "pruefen --harness pi --huelle /h/..",
            "pruefen --harness pi --huelle /h.js --konfig /k",
            "pruefen --harness pi --huelle /h.js --ordner /o",
            "pruefen --harness pi --huelle /h.js --huelle /h.js",
            "pruefen --harness opencode --huelle /h.js",
            "pruefen --harness opencode --konfig /k --ordner /o",
            "pruefen --harness opencode --konfig /k --huelle /h.js",
            "pruefen --harness copilot --huelle /h.js",
            "pruefen --harness copilot --konfig /k",
            "pruefen --harness copilot --ordner /o --huelle /h.js",
            "pruefen --harness copilot --ordner /o --konfig /k",
            "pruefen --harness pi --huelle /h.js --melden /a",
            "pruefen --melden /a --harness pi --huelle /h.js",
            "pruefen --harness opencode --konfig /k --melden /a",
            "pruefen --melden /a --harness opencode --konfig /k",
            "pruefen --harness pi --melden /a",
            "pruefen --harness opencode --melden /a",
            "pruefen --harness claude --huelle /h.js",
            "pruefen --harness Pi --huelle /h.js",
            "pruefen --harness copilot --ordner /o --ordner /p",
            "pruefen --harness copilot --ordner /o --regeln /r",
            "pruefen --harness copilot --ordner",
            "x --format copilot --ereignis vor",
        ] {
            assert_eq!(a(text), None, "{text}");
        }
    }

    /// `--melden` (section 2): 2 to 100 bytes with `/` at the start, in any place among the options; an empty value too is
    /// `gate.aufruf`.
    #[test]
    fn melden() {
        let mit = |ort: &str| {
            Some(Aufruf::Pruefe {
                format: Format::Copilot,
                art: Art::Vor,
                regeln: None,
                melden: Some(ort.to_owned()),
            })
        };
        assert_eq!(
            a("pruefe --format copilot --ereignis vor --melden /a"),
            mit("/a")
        );
        assert_eq!(
            a("pruefe --melden /a --format copilot --ereignis vor"),
            mit("/a")
        );
        let lang = format!("/{}", "a".repeat(ORT_MAX - 1));
        let zu_lang = format!("/{}", "a".repeat(ORT_MAX));
        assert_eq!(
            a(&format!(
                "pruefe --format copilot --ereignis vor --melden {lang}"
            )),
            mit(&lang)
        );
        assert_eq!(
            a(&format!(
                "pruefe --format copilot --ereignis vor --melden {zu_lang}"
            )),
            None
        );
        let leer: Vec<OsString> = [
            "pruefe",
            "--format",
            "copilot",
            "--ereignis",
            "vor",
            "--melden",
            "",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        assert_eq!(lesen(&leer), None);
        assert_eq!(
            a("pruefe --format wb --ereignis vor --melden /a"),
            Some(Aufruf::Pruefe {
                format: Format::Wb,
                art: Art::Vor,
                regeln: None,
                melden: Some("/a".to_owned()),
            })
        );
        assert_eq!(
            a("pruefen --melden /a --harness copilot --ordner /o"),
            Some(Aufruf::Pruefen {
                ordner: OsString::from("/o"),
                melden: Some("/a".to_owned()),
            })
        );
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
                melden: None,
            })
        );
        let p = ["pruefen", "--harness", "copilot", "--ordner", "o"];
        assert_eq!(lesen(&mit(&p, 2)), None);
        let m = [
            "pruefe",
            "--format",
            "copilot",
            "--ereignis",
            "vor",
            "--melden",
            "/a",
        ];
        assert_eq!(lesen(&mit(&m, 6)), None);
        assert_eq!(
            lesen(&mit(&p, 4)),
            Some(Aufruf::Pruefen {
                ordner: roh.clone(),
                melden: None,
            })
        );
    }
}
