//! The grants of step 6d and of the installer, called as the product calls them, for the measurement in a Windows VM. Each call
//! writes one line and ends with 0 (done), 64 (usage) or 70 (an error of winsys, named in the line).
//!
//! ```text
//! freigaben faehigkeit                                   FAEHIGKEIT|sid=<S-1-15-3-1024-…>
//! freigaben setzen <ac-name> <arbeitsordner> [<programmordner> ...]
//!                                                        profil_anlegen, then freigaben_setzen; SETZEN|ac=<sid>|ordner=<folder>|ergebnis=..
//! freigaben entfernen <ac-name> <arbeitsordner> [<programmordner> ...]
//!                                                        freigaben_entfernen for the SID of the name; ENTFERNEN|ac=<sid>|ergebnis=..
//! freigaben installer-setzen                             installer_freigaben_setzen; INSTALLER_SETZEN|ergebnis=..
//! freigaben installer-entfernen                          installer_freigaben_entfernen; INSTALLER_ENTFERNEN|ergebnis=..
//! ```
//!
//! A test program, no part of a shipped build, without `unsafe`.

#![forbid(unsafe_code)]
#![allow(clippy::print_stdout)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn ergebnis(r: Result<(), winsys::Fehler>) -> (String, u8) {
    match r {
        Ok(()) => ("ok".to_owned(), 0),
        Err(e) => (format!("{e:?}"), 70),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let befehl = args.first().map(String::as_str);
    let (zeile, code) = match (befehl, args.get(1..).unwrap_or(&[])) {
        (Some("faehigkeit"), []) => match winsys::faehigkeit_sid() {
            Ok(s) => (format!("FAEHIGKEIT|sid={}", s.text()), 0),
            Err(e) => (format!("FAEHIGKEIT|ergebnis={e:?}"), 70),
        },
        (Some("setzen"), [name, arbeit, programme @ ..]) => {
            let p: Vec<PathBuf> = programme.iter().map(PathBuf::from).collect();
            let p: Vec<&Path> = p.iter().map(PathBuf::as_path).collect();
            match winsys::profil_anlegen(name) {
                Err(e) => (format!("SETZEN|profil={e:?}"), 70),
                Ok(sid) => {
                    let ordner = winsys::containerordner(&sid)
                        .map_or_else(|e| format!("{e:?}"), |o| o.display().to_string());
                    let (r, c) = ergebnis(winsys::freigaben_setzen(&sid, Path::new(arbeit), &p, &[]));
                    (
                        format!("SETZEN|ac={}|ordner={ordner}|ergebnis={r}", sid.text()),
                        c,
                    )
                }
            }
        }
        (Some("entfernen"), [name, arbeit, programme @ ..]) => {
            let p: Vec<PathBuf> = programme.iter().map(PathBuf::from).collect();
            let p: Vec<&Path> = p.iter().map(PathBuf::as_path).collect();
            match winsys::appcontainer_sid(name) {
                Err(e) => (format!("ENTFERNEN|sid={e:?}"), 70),
                Ok(sid) => {
                    let (r, c) = ergebnis(winsys::freigaben_entfernen(&sid, Path::new(arbeit), &p, &[]));
                    (format!("ENTFERNEN|ac={}|ergebnis={r}", sid.text()), c)
                }
            }
        }
        (Some("installer-setzen"), []) => {
            let (r, c) = ergebnis(winsys::installer_freigaben_setzen());
            (format!("INSTALLER_SETZEN|ergebnis={r}"), c)
        }
        (Some("installer-entfernen"), []) => {
            let (r, c) = ergebnis(winsys::installer_freigaben_entfernen());
            (format!("INSTALLER_ENTFERNEN|ergebnis={r}"), c)
        }
        _ => ("AUFRUF|freigaben faehigkeit | setzen|entfernen <ac-name> <arbeitsordner> [<programmordner> ...] | installer-setzen | installer-entfernen".to_owned(), 64),
    };
    println!("{zeile}");
    ExitCode::from(code)
}
