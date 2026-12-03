//! The load check of the C runtime at the start of the service (contract `windows-einschluss`, section "Ladeprüfung der
//! C-Laufzeit"): the pure decision over the paths the system part gathers. The system part, [`crate::sys::laufzeit_pruefen`], serves
//! a second caller: the check `laufzeit` of `wb pruefen` (point 8 of the section; decision of the orchestrator, 03.12.2026).
//!
//! Under `x86_64-pc-windows-msvc` the service links the C runtime dynamically (`vcruntime140.dll`, `ucrtbase.dll` through the
//! `api-ms-win-crt-*` sets). Missing in the system directory, the loader takes `vcruntime140.dll` silently from the program
//! folder or from a folder in `PATH` (measured 02.12.2026). Before the control pipe exists, the service asks the system for
//! the final path of every loaded module with one of the names of [`MODULE`]; only the system directory is good. Every other
//! folder, a module that is not loaded where it must be, and every error of a query end the service with
//! [`crate::sys::LAUFZEIT_FREMD`] (fail closed).
//!
//! The comparison works on final paths (`GetFinalPathNameByHandleW` of an open handle, both for the module and for the system
//! directory): they carry long names, the spelling of the volume and no junction or link, so short names and redirection are
//! resolved before this module sees a path. The comparison here is exact up to the prefix `\\?\` of a local drive and the case
//! of ASCII letters; anything else (a short name left over, `.` or `..`, another volume form, a UNC path) does not count as
//! equal, so a doubt ends red and never green.

/// The modules of the C runtime whose folder counts, in lower case.
pub const MODULE: [&str; 2] = ["vcruntime140.dll", "ucrtbase.dll"];

/// Why the check is red. The line of [`Befund::zeile`] names the module and the kind, never a path (a path may hold the name of
/// a person).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Befund {
    /// The module is loaded from a folder other than the system directory.
    Fremd {
        /// The name of the module (one of [`MODULE`]).
        modul: &'static str,
    },
    /// The module is not loaded, although the build needs it (msvc).
    Fehlt {
        /// The name of the module (one of [`MODULE`]).
        modul: &'static str,
    },
    /// A query of the system failed: the step and the Win32 code (0 when the step has none, e.g. a path that is no UTF-16).
    Abfrage {
        /// The step that failed (a fixed word).
        schritt: &'static str,
        /// The Win32 code of the step, or 0.
        code: u32,
    },
}

impl Befund {
    /// The one line of diagnosis on stderr, without a path.
    #[must_use]
    pub fn zeile(&self) -> String {
        let grund = match self {
            Self::Fremd { modul } => format!("{modul} nicht aus dem Systemverzeichnis geladen"),
            Self::Fehlt { modul } => format!("{modul} nicht geladen"),
            Self::Abfrage { schritt, code } => {
                format!("Abfrage {schritt} gescheitert (Fehler {code})")
            }
        };
        format!(
            "wb-plattform: Ladeprüfung der C-Laufzeit rot: {grund}; Dienst endet mit {}",
            crate::sys::LAUFZEIT_FREMD
        )
    }
}

/// Whether the file name of `pfad` (the part after the last `\`) is `name`, up to the case of ASCII letters.
#[must_use]
pub fn ist_modul(pfad: &str, name: &str) -> bool {
    let datei = pfad.rsplit('\\').next().unwrap_or(pfad);
    datei.eq_ignore_ascii_case(name)
}

/// The path without the prefix `\\?\` (`\\?\C:\…` becomes `C:\…`). What is left of another form (`\\?\UNC\…`,
/// `\\?\Volume{…}\…`) or a path in NT form (`\??\…`) does not start with a drive, and [`im_system`] refuses it.
fn ohne_praefix(pfad: &str) -> &str {
    pfad.strip_prefix(r"\\?\").unwrap_or(pfad)
}

/// `X:\` at the start: one ASCII letter, a colon and a backslash.
fn laufwerk(pfad: &str) -> bool {
    let b = pfad.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// Whether the final path `datei` of a module lies directly in the final path `system` of the system directory.
///
/// Both lose the prefix `\\?\` of a local drive and `system` a trailing `\`; then both must start with a drive (`X:\`, so the
/// root of a drive is never a system directory), and `datei` must be `system`, a `\` and a file name without `\`. Letters
/// compare without regard to ASCII case only: Windows compares names with the upcase table of the volume, and a wider fold
/// (Unicode `to_uppercase`) would make `ſ` equal to `S`, a different folder on NTFS. Both paths come from the same call in the
/// spelling of the volume, so the narrower fold never turns a real match red. A path with `.` or `..` as a part never matches.
#[must_use]
pub fn im_system(system: &str, datei: &str) -> bool {
    let system = ohne_praefix(system);
    let system = system.strip_suffix('\\').unwrap_or(system);
    let datei = ohne_praefix(datei);
    if !laufwerk(system) || !laufwerk(datei) {
        return false;
    }
    let Some((ordner, name)) = datei.rsplit_once('\\') else {
        return false;
    };
    !name.is_empty()
        && name != "."
        && name != ".."
        && ordner.eq_ignore_ascii_case(system)
        && !system.split('\\').any(|teil| teil == "." || teil == "..")
}

/// The decision: `system` is the final path of the system directory, `module` names for each module of [`MODULE`] the final
/// paths of all loaded modules with that file name (normally none or one). `pflicht` (msvc) makes a module that is not loaded
/// red; without it (gnu) a module that is not loaded is fine, a loaded one must still lie in the system directory.
///
/// # Errors
///
/// The first [`Befund`] in the order of `module`: a module without path under `pflicht`, or a path outside the system directory.
pub fn entscheiden(
    system: &str,
    module: &[(&'static str, Vec<String>)],
    pflicht: bool,
) -> Result<(), Befund> {
    for (modul, pfade) in module {
        if pfade.is_empty() && pflicht {
            return Err(Befund::Fehlt { modul });
        }
        if pfade.iter().any(|p| !im_system(system, p)) {
            return Err(Befund::Fremd { modul });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = r"\\?\C:\Windows\System32";

    fn eins(modul: &'static str, pfad: &str) -> (&'static str, Vec<String>) {
        (modul, vec![pfad.to_owned()])
    }

    fn beide(vc: &str, ucrt: &str) -> Vec<(&'static str, Vec<String>)> {
        vec![eins(MODULE[0], vc), eins(MODULE[1], ucrt)]
    }

    #[test]
    fn system32_ist_gut() {
        let m = beide(
            r"\\?\C:\Windows\System32\VCRUNTIME140.dll",
            r"\\?\C:\Windows\System32\ucrtbase.dll",
        );
        assert_eq!(entscheiden(S, &m, true), Ok(()));
        assert_eq!(entscheiden(S, &m, false), Ok(()));
    }

    #[test]
    fn programmordner_und_path_sind_fremd() {
        for fremd in [
            r"\\?\C:\Programme\Werkbank\vcruntime140.dll",
            r"\\?\C:\Program Files\Python315\VCRUNTIME140.dll",
            r"C:\Program Files\Python315\vcruntime140.dll",
        ] {
            let m = beide(fremd, r"\\?\C:\Windows\System32\ucrtbase.dll");
            assert_eq!(
                entscheiden(S, &m, true),
                Err(Befund::Fremd {
                    modul: "vcruntime140.dll"
                }),
                "{fremd}"
            );
            assert_eq!(
                entscheiden(S, &m, false),
                Err(Befund::Fremd {
                    modul: "vcruntime140.dll"
                }),
                "{fremd}"
            );
        }
        let m = beide(
            r"\\?\C:\Windows\System32\vcruntime140.dll",
            r"\\?\D:\Werkzeug\ucrtbase.dll",
        );
        assert_eq!(
            entscheiden(S, &m, true),
            Err(Befund::Fremd {
                modul: "ucrtbase.dll"
            })
        );
    }

    #[test]
    fn nicht_geladen_nur_unter_msvc_rot() {
        let m = vec![
            (MODULE[0], Vec::new()),
            eins(MODULE[1], r"\\?\C:\Windows\System32\ucrtbase.dll"),
        ];
        assert_eq!(
            entscheiden(S, &m, true),
            Err(Befund::Fehlt {
                modul: "vcruntime140.dll"
            })
        );
        assert_eq!(entscheiden(S, &m, false), Ok(()));
        let m = vec![
            eins(MODULE[0], r"\\?\C:\Windows\System32\vcruntime140.dll"),
            (MODULE[1], Vec::new()),
        ];
        assert_eq!(
            entscheiden(S, &m, true),
            Err(Befund::Fehlt {
                modul: "ucrtbase.dll"
            })
        );
        assert_eq!(entscheiden(S, &[], true), Ok(()));
    }

    #[test]
    fn zwei_geladene_eines_fremd_ist_rot() {
        let m = vec![(
            MODULE[0],
            vec![
                r"\\?\C:\Windows\System32\vcruntime140.dll".to_owned(),
                r"\\?\C:\Temp\vcruntime140.dll".to_owned(),
            ],
        )];
        assert_eq!(
            entscheiden(S, &m, true),
            Err(Befund::Fremd {
                modul: "vcruntime140.dll"
            })
        );
        assert_eq!(
            entscheiden(
                S,
                &[(MODULE[0], vec![r"\\?\C:\Temp\vcruntime140.dll".to_owned()])],
                false
            ),
            Err(Befund::Fremd {
                modul: "vcruntime140.dll"
            })
        );
    }

    #[test]
    fn gross_klein_und_praefix() {
        for s in [
            S,
            r"C:\Windows\System32",
            r"c:\windows\system32\",
            r"\\?\C:\WINDOWS\SYSTEM32\",
        ] {
            for d in [
                r"\\?\C:\Windows\System32\vcruntime140.dll",
                r"C:\WINDOWS\system32\VCRUNTIME140.DLL",
                r"\\?\c:\windows\SYSTEM32\vcruntime140.dll",
            ] {
                assert!(im_system(s, d), "{s} {d}");
            }
        }
    }

    #[test]
    fn andere_formen_zaehlen_nie_als_gleich() {
        for d in [
            // short names: the final path has none; if one is left, the check is red
            r"\\?\C:\WINDOWS~1\SYSTEM~1\vcruntime140.dll",
            r"C:\Windows\SYSTEM~1\vcruntime140.dll",
            // the folder above, below, beside
            r"\\?\C:\Windows\vcruntime140.dll",
            r"\\?\C:\Windows\System32\sub\vcruntime140.dll",
            r"\\?\C:\Windows\System32x\vcruntime140.dll",
            r"\\?\C:\Windows\System3\vcruntime140.dll",
            r"\\?\C:\Windows\SysWOW64\vcruntime140.dll",
            // another drive, dots, no file name
            r"\\?\D:\Windows\System32\vcruntime140.dll",
            r"\\?\C:\Windows\System32\.\vcruntime140.dll",
            r"\\?\C:\Windows\System32\..\System32\vcruntime140.dll",
            r"\\?\C:\Windows\System32\",
            r"\\?\C:\Windows\System32\.",
            r"\\?\C:\Windows\System32\..",
            // other forms of a path: UNC, volume GUID, NT form, relative, forward slashes
            r"\\?\UNC\server\c$\Windows\System32\vcruntime140.dll",
            r"\\server\c$\Windows\System32\vcruntime140.dll",
            r"\\?\Volume{0a1b2c3d-0000-0000-0000-000000000000}\Windows\System32\vcruntime140.dll",
            r"\??\C:\Windows\System32\vcruntime140.dll",
            r"\Device\HarddiskVolume3\Windows\System32\vcruntime140.dll",
            r"Windows\System32\vcruntime140.dll",
            "C:/Windows/System32/vcruntime140.dll",
            // a wider case fold would make the long s equal to S
            "\\\\?\\C:\\Windows\\\u{17f}ystem32\\vcruntime140.dll",
            "",
        ] {
            assert!(!im_system(S, d), "{d}");
        }
        // a strange system directory matches nothing
        for s in [
            "",
            r"\\?\",
            "C:",
            r"C:\Windows\.",
            r"C:\Windows\System32\..",
        ] {
            assert!(
                !im_system(s, r"C:\Windows\System32\vcruntime140.dll"),
                "{s}"
            );
        }
        assert!(!im_system(
            r"C:\Windows\.",
            r"C:\Windows\.\vcruntime140.dll"
        ));
        // the root of a drive is no system directory
        for s in ["C:", r"C:\", r"\\?\C:\"] {
            assert!(!im_system(s, r"C:\vcruntime140.dll"), "{s}");
        }
    }

    #[test]
    fn modulname() {
        assert!(ist_modul(
            r"C:\Windows\System32\VCRUNTIME140.dll",
            "vcruntime140.dll"
        ));
        assert!(ist_modul("ucrtbase.dll", "ucrtbase.dll"));
        assert!(!ist_modul(r"C:\x\vcruntime140_1.dll", "vcruntime140.dll"));
        assert!(!ist_modul(r"C:\vcruntime140.dll\x.dll", "vcruntime140.dll"));
        assert!(!ist_modul(r"C:\x\avcruntime140.dll", "vcruntime140.dll"));
    }

    #[test]
    fn zeile_ohne_pfad() {
        assert_eq!(
            Befund::Fremd {
                modul: "vcruntime140.dll"
            }
            .zeile(),
            "wb-plattform: Ladeprüfung der C-Laufzeit rot: vcruntime140.dll nicht aus dem Systemverzeichnis geladen; Dienst endet mit 78"
        );
        assert_eq!(
            Befund::Fehlt {
                modul: "ucrtbase.dll"
            }
            .zeile(),
            "wb-plattform: Ladeprüfung der C-Laufzeit rot: ucrtbase.dll nicht geladen; Dienst endet mit 78"
        );
        assert_eq!(
            Befund::Abfrage {
                schritt: "GetFinalPathNameByHandleW",
                code: 5
            }
            .zeile(),
            "wb-plattform: Ladeprüfung der C-Laufzeit rot: Abfrage GetFinalPathNameByHandleW gescheitert (Fehler 5); Dienst endet mit 78"
        );
    }
}
