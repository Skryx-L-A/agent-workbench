//! The commands of `wb` (contract, section 3): reading the call, running it, the lines on stdout and stderr.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::sichern::{aufraeumen, schluessel_des_rechners, sichern};
use crate::umgebung::Umgebung;
use crate::wiederherstellen::{Auftrag, wiederherstellen, zurueck};
use crate::{Bericht, Code, pfade, schluessel};

/// What a command gives back: exit code and the lines of both streams.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ausgabe {
    /// The exit code.
    pub rc: u8,
    /// The lines on stdout.
    pub stdout: Vec<String>,
    /// The lines on stderr; the last one is the line of the code.
    pub stderr: Vec<String>,
}

/// A call, read from the arguments after `wb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aufruf {
    /// `wb sichern [<ziel>]`
    Sichern(Option<PathBuf>),
    /// `wb wiederherstellen <datei> …`
    Wiederherstellen(Auftrag),
    /// `wb wiederherstellen --zurueck`
    Zurueck,
    /// `wb sicherung aufraeumen [<ziel>]`
    Aufraeumen(Option<PathBuf>),
    /// `wb sicherung schluessel anlegen`
    SchluesselAnlegen,
    /// `wb sicherung schluessel ausgeben <datei>`
    SchluesselAusgeben(PathBuf),
}

/// True for the first word of a command of this crate.
#[must_use]
pub fn ist_befehl(erstes: &str) -> bool {
    matches!(erstes, "sichern" | "wiederherstellen" | "sicherung")
}

fn positional(a: &str) -> Result<PathBuf, Code> {
    if a.starts_with('-') || a.is_empty() {
        return Err(Code::Aufruf);
    }
    Ok(PathBuf::from(a))
}

/// Reads the call. Every option outside section 3 is `sich.aufruf`.
///
/// # Errors
/// [`Code::Aufruf`].
pub fn lesen(args: &[String]) -> Result<Aufruf, Code> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["sichern"] => Ok(Aufruf::Sichern(None)),
        ["sichern", z] => Ok(Aufruf::Sichern(Some(positional(z)?))),
        ["wiederherstellen", "--zurueck"] => Ok(Aufruf::Zurueck),
        ["wiederherstellen", datei, rest @ ..] => {
            let mut auftrag = Auftrag {
                datei: positional(datei)?,
                ..Auftrag::default()
            };
            let mut i = 0;
            while i < rest.len() {
                match (rest[i], rest.get(i + 1)) {
                    ("--schluessel", Some(w)) if auftrag.schluessel.is_none() => {
                        auftrag.schluessel = Some(positional(w)?);
                        i += 2;
                    }
                    ("--pruefziel", Some(w)) if auftrag.pruefziel.is_none() => {
                        auftrag.pruefziel = Some(positional(w)?);
                        i += 2;
                    }
                    ("--nur-pruefen", _) if !auftrag.nur_pruefen => {
                        auftrag.nur_pruefen = true;
                        i += 1;
                    }
                    _ => return Err(Code::Aufruf),
                }
            }
            Ok(Aufruf::Wiederherstellen(auftrag))
        }
        ["sicherung", "aufraeumen"] => Ok(Aufruf::Aufraeumen(None)),
        ["sicherung", "aufraeumen", z] => Ok(Aufruf::Aufraeumen(Some(positional(z)?))),
        ["sicherung", "schluessel", "anlegen"] => Ok(Aufruf::SchluesselAnlegen),
        ["sicherung", "schluessel", "ausgeben", d] => {
            Ok(Aufruf::SchluesselAusgeben(positional(d)?))
        }
        _ => Err(Code::Aufruf),
    }
}

/// Runs a call from the arguments after `wb`.
#[must_use]
pub fn ausfuehren(args: &[String], env: &dyn Umgebung) -> Ausgabe {
    let mut bericht = Bericht::default();
    let mut stdout = Vec::new();
    let ergebnis = lesen(args).and_then(|aufruf| match aufruf {
        Aufruf::Sichern(z) => sichern(env, z.as_deref(), &mut bericht).map(|p| {
            stdout.push(p.to_string_lossy().into_owned());
        }),
        Aufruf::Wiederherstellen(a) => wiederherstellen(env, &a, &mut bericht).map(|_| ()),
        Aufruf::Zurueck => zurueck(env),
        Aufruf::Aufraeumen(z) => aufraeumen(env, z.as_deref(), &mut bericht),
        Aufruf::SchluesselAnlegen => schluessel_anlegen(env),
        Aufruf::SchluesselAusgeben(d) => schluessel_ausgeben(env, &d),
    });
    let code = ergebnis.err().unwrap_or(Code::Ok);
    if code != Code::Ok {
        stdout.clear();
    }
    bericht.zeile(code.zeile());
    Ausgabe {
        rc: code.rc(),
        stdout,
        stderr: bericht.zeilen,
    }
}

/// `wb sicherung schluessel anlegen` (section 6).
///
/// # Errors
/// `sich.nicht_erhoeht`, `sich.schluessel_besteht`, `sich.intern`.
pub fn schluessel_anlegen(env: &dyn Umgebung) -> Result<(), Code> {
    if !env.erhoeht() {
        return Err(Code::NichtErhoeht);
    }
    let mut k = [0u8; 32];
    env.zufall(&mut k)?;
    schluessel_ablegen(env, &k)
}

/// Puts a key at the place of section 6; never over an existing one.
///
/// # Errors
/// `sich.schluessel_besteht`, `sich.intern`.
pub fn schluessel_ablegen(env: &dyn Umgebung, k: &[u8; 32]) -> Result<(), Code> {
    let ordner = env.schluessel_ordner();
    if fs::symlink_metadata(&ordner).is_err() {
        fs::create_dir_all(&ordner).map_err(|_| Code::Intern)?;
    }
    env.schluessel_rechte_setzen(&ordner, true)?;
    let pfad = ordner.join("schluessel");
    let mut f = match pfade::neu_anlegen(&pfad) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Code::SchluesselBesteht);
        }
        Err(_) => return Err(Code::Intern),
    };
    let geschrieben = f
        .write_all(schluessel::datei_text(k).as_bytes())
        .and_then(|()| f.sync_all())
        .map_err(|_| Code::Intern)
        .and_then(|()| env.schluessel_rechte_setzen(&pfad, false));
    if geschrieben.is_err() {
        let _ = fs::remove_file(&pfad);
        return geschrieben;
    }
    pfade::ordner_sync(&ordner);
    Ok(())
}

/// `wb sicherung schluessel ausgeben <datei>` (section 6).
///
/// # Errors
/// `sich.nicht_erhoeht`, the codes of the key, `sich.ausgabe_verboten`, `sich.ausgabe_besteht`.
pub fn schluessel_ausgeben(env: &dyn Umgebung, datei: &Path) -> Result<(), Code> {
    if !env.erhoeht() {
        return Err(Code::NichtErhoeht);
    }
    let k = schluessel_des_rechners(env)?;
    let im_ziel = env
        .einstellungen()
        .ok()
        .and_then(|e| e.ziel)
        .is_some_and(|z| {
            datei.starts_with(&z)
                || fs::canonicalize(datei.parent().unwrap_or(datei))
                    .is_ok_and(|p| p.starts_with(&z))
        });
    if im_ziel || pfade::gesperrt(env, datei, None) {
        return Err(Code::AusgabeVerboten);
    }
    let mut f = match pfade::neu_anlegen(datei) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Code::AusgabeBesteht);
        }
        Err(_) => return Err(Code::ZielUnbeschreibbar),
    };
    let r = f
        .write_all(schluessel::datei_text(&k).as_bytes())
        .and_then(|()| f.sync_all());
    if r.is_err() {
        let _ = fs::remove_file(datei);
        return Err(Code::ZielUnbeschreibbar);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn aufrufe() {
        assert_eq!(lesen(&a(&["sichern"])), Ok(Aufruf::Sichern(None)));
        assert_eq!(
            lesen(&a(&["sichern", "/z"])),
            Ok(Aufruf::Sichern(Some("/z".into())))
        );
        assert_eq!(lesen(&a(&["sichern", "--force"])), Err(Code::Aufruf));
        assert_eq!(
            lesen(&a(&["wiederherstellen", "--zurueck"])),
            Ok(Aufruf::Zurueck)
        );
        for bad in [
            &["wiederherstellen", "/d", "--ohne-pruefung"][..],
            &["wiederherstellen", "/d", "--skip-verify"],
            &["wiederherstellen", "/d", "--force"],
            &["wiederherstellen", "/d", "--halt-nach-stufe", "7"],
            &["wiederherstellen", "/d", "--nur-pruefen", "--nur-pruefen"],
            &["wiederherstellen", "/d", "--schluessel"],
            &["sicherung", "schluessel"],
            &["sicherung", "schluessel", "ausgeben"],
            &[],
        ] {
            assert_eq!(lesen(&a(bad)), Err(Code::Aufruf), "{bad:?}");
        }
        let Ok(Aufruf::Wiederherstellen(w)) = lesen(&a(&[
            "wiederherstellen",
            "/d",
            "--nur-pruefen",
            "--pruefziel",
            "/p",
            "--schluessel",
            "/k",
        ])) else {
            panic!("call");
        };
        assert!(w.nur_pruefen);
        assert_eq!(w.pruefziel, Some("/p".into()));
        assert_eq!(w.schluessel, Some("/k".into()));
        assert!(ist_befehl("sicherung") && !ist_befehl("vorgabe"));
    }
}
