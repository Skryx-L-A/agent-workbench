//! The program `wb-runner` (contract `runner`, section 3): the calls, the main loop with its pauses, the exit codes and the one
//! line on stderr. Under macOS and every other system without a build each call but `--version` ends with exit 69,
//! `runner.plattform` (decision of the orchestrator, 16.12.2026, R-7).

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::ablage::{self, Kette, Zustandsordner};
use crate::ablauf::{Abholung, DienstKanal, Ende, Runner, Uhr, Welt};
use crate::codes::Code;
use crate::dienstweg::Dienstweg;
use crate::koppeln::{Geraet, koppeln};
use crate::netz::{Adresse, Https};
use crate::zustand::{Bestand, Konfiguration};

/// The version in `wb-runner --version`.
pub const FASSUNG: &str = "1";

/// The longest line `koppeln` reads from stdin; a code has 62 characters.
const LAENGSTE_CODEZEILE: u64 = 256;

/// The shortest and the longest pause after a failure (contract `runner`, section 3.2, step 5).
const PAUSE_MIN: Duration = Duration::from_secs(1);
const PAUSE_MAX: Duration = Duration::from_secs(60);

/// Whether this system has a build of the runner.
#[must_use]
pub fn plattform_gebaut() -> bool {
    cfg!(any(target_os = "linux", windows))
}

/// The clock of the system.
#[derive(Debug, Clone, Copy, Default)]
pub struct Systemuhr;

impl Uhr for Systemuhr {
    fn jetzt_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|d| i64::try_from(d.as_millis()).ok())
            .unwrap_or(0)
    }
}

/// The whole program: `args` with the name of the program first. Returns the exit code.
#[must_use]
pub fn programm(args: &[OsString]) -> u8 {
    let Some(teile) = args
        .iter()
        .skip(1)
        .map(|a| a.to_str())
        .collect::<Option<Vec<&str>>>()
    else {
        return fehler(Code::Aufruf);
    };
    if teile.as_slice() == ["--version"] {
        let _ = writeln!(std::io::stdout(), "wb-runner {FASSUNG}");
        return 0;
    }
    if !plattform_gebaut() {
        return fehler(Code::Plattform);
    }
    let ergebnis = befehl(&teile).and_then(|b| match b {
        Befehl::Koppeln => aufruf_koppeln(),
        Befehl::Dienst => aufruf_dienst(),
        Befehl::Stand => aufruf_stand(),
        Befehl::Entkoppeln => aufruf_entkoppeln(),
    });
    match ergebnis {
        Ok(()) => 0,
        Err(c) => fehler(c),
    }
}

/// A known call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Befehl {
    Koppeln,
    Dienst,
    Stand,
    Entkoppeln,
}

/// The call of the arguments after the name of the program. `koppeln` takes no argument: the code comes on stdin. A `--code`
/// in any form ends with `runner.code_argument`, whose reason names the new way; the code is never taken from the command line
/// (contract `runner`, addendum 17.12.2026, section 15).
fn befehl(teile: &[&str]) -> Result<Befehl, Code> {
    match teile {
        ["koppeln"] => Ok(Befehl::Koppeln),
        ["koppeln", rest @ ..] if rest.iter().any(|a| a.starts_with("--code")) => {
            Err(Code::CodeArgument)
        }
        ["dienst"] => Ok(Befehl::Dienst),
        ["stand"] => Ok(Befehl::Stand),
        ["entkoppeln"] => Ok(Befehl::Entkoppeln),
        _ => Err(Code::Aufruf),
    }
}

/// The code of the coupling: one line from `eingabe`, with or without a terminal, at most [`LAENGSTE_CODEZEILE`] bytes, the end
/// of the line (`\n` or `\r\n`) removed. A line out of the form of a code is `runner.aufruf`.
fn code_lesen(eingabe: impl BufRead) -> Result<String, Code> {
    let mut zeile = String::new();
    eingabe
        .take(LAENGSTE_CODEZEILE)
        .read_line(&mut zeile)
        .map_err(|_| Code::Aufruf)?;
    let ohne = zeile.strip_suffix('\n').unwrap_or(&zeile);
    let code = ohne.strip_suffix('\r').unwrap_or(ohne);
    if vergabe::form::ist_kopplungscode(code) {
        Ok(code.to_owned())
    } else {
        Err(Code::Aufruf)
    }
}

/// Writes `wb-runner: <code> <grund>` on stderr and returns the exit code.
fn fehler(c: Code) -> u8 {
    let _ = writeln!(std::io::stderr(), "wb-runner: {} {}", c.code(), c.grund());
    c.exit()
}

/// The first step of every call but `--version`: the shield against core images (section 2.5).
#[cfg_attr(
    not(unix),
    allow(
        clippy::unnecessary_wraps,
        reason = "the shield exists under Unix only"
    )
)]
fn abschirmen() -> Result<(), Code> {
    // the note of the shield goes to stderr as one line, and the runner goes on (as `wb-dienst`)
    #[cfg(unix)]
    if let Some(hinweis) = kernabbild::abschirmen()
        .map_err(|_| Code::Abschirmung)?
        .hinweis
    {
        let _ = writeln!(std::io::stderr(), "wb-runner: {}", hinweis.text());
    }
    Ok(())
}

fn vorbereiten(anlegen: bool) -> Result<(Konfiguration, Zustandsordner), Code> {
    abschirmen()?;
    let k = ablage::konfiguration().map_err(|_| Code::Konfiguration)?;
    let z = Zustandsordner::oeffnen(Path::new(&k.zustand), anlegen).map_err(|_| Code::Zustand)?;
    Ok((k, z))
}

fn https(k: &Konfiguration) -> Result<Https, Code> {
    let a = Adresse::lesen(&k.server).ok_or(Code::Konfiguration)?;
    Https::neu(a).map_err(|_| Code::Server)
}

fn aufruf_koppeln() -> Result<(), Code> {
    let (k, mut z) = vorbereiten(true)?;
    sperre_pruefen(&z)?;
    if z.hat_schluessel() {
        return Err(Code::BereitsGekoppelt);
    }
    let code = code_lesen(std::io::stdin().lock())?;
    let (seed, schluessel) = ablage::Geraeteschluessel::erzeugen().map_err(|_| Code::Zustand)?;
    let mut server = https(&k)?;
    let geraet = Geraet {
        oeffentlich: schluessel.oeffentlich(),
        signierer: &schluessel,
    };
    // The fingerprint goes to stdout as one line, so that the human compares it with the surface (contract vergabe, section 3.2).
    let mut anzeigen = |f: &str| {
        let _ = writeln!(std::io::stdout(), "fingerabdruck: {f}");
    };
    let kopplung = koppeln(
        &code,
        &geraet,
        &Systemuhr,
        &mut server,
        &mut std::thread::sleep,
        &mut anzeigen,
    )?;
    // The key reaches the folder only with a confirmed coupling, and after it (N4).
    z.kopplung_ablegen(&seed, &Bestand::neu(kopplung))
        .map_err(|_| Code::Zustand)
}

/// A lock in the state folder (after `vg.widerrufen`) stops `koppeln` and `dienst` with `runner.widerrufen` until
/// `entkoppeln` (section 15).
fn sperre_pruefen(z: &Zustandsordner) -> Result<(), Code> {
    match z.gesperrt() {
        Ok(false) => Ok(()),
        Ok(true) => Err(Code::Widerrufen),
        Err(_) => Err(Code::Zustand),
    }
}

/// After `vg.widerrufen` in an answer that passed the check of contract vergabe, section 15 (signed by the assignment point,
/// bound to this device and this request): first the lock, then the removal of key, coupling and assignments as by `entkoppeln`,
/// which removes the lock last (contract `runner`, section 16). If the removal fails, the lock stays and stops `koppeln` and
/// `dienst` until `entkoppeln`; without the lock first, a failed removal would leave key and coupling, and the next `dienst` would
/// go to the network again.
fn nach_widerruf(z: &Zustandsordner) -> Code {
    let gesperrt = z.sperren().is_ok();
    match (z.entkoppeln(), gesperrt) {
        (Ok(()), _) | (Err(_), true) => Code::Widerrufen,
        (Err(_), false) => Code::Zustand,
    }
}

/// Writes `wb-runner: <code> <grund>` on stderr while the loop goes on.
fn hinweis(c: Code) {
    let _ = writeln!(std::io::stderr(), "wb-runner: {} {}", c.code(), c.grund());
}

fn aufruf_dienst() -> Result<(), Code> {
    let (k, z) = vorbereiten(false)?;
    sperre_pruefen(&z)?;
    let (bestand, schluessel) = z
        .laden()
        .map_err(|_| Code::Zustand)?
        .ok_or(Code::NichtGekoppelt)?;
    let mut server = https(&k)?;
    let mut dienst = Dienstweg::neu(PathBuf::from(&k.dienst_socket));
    let mut ablage = z.clone();
    let mut kette = Kette::neu(z.pfad());
    let stopp = signale()?;
    let mut runner = Runner::neu(bestand, Box::new(schluessel));
    let mut pause = PAUSE_MIN;
    while !stopp.load(Ordering::SeqCst) {
        let mut welt = Welt {
            uhr: &Systemuhr,
            server: &mut server,
            dienst: &mut dienst,
            ablage: &mut ablage,
            protokoll: &mut kette,
        };
        let warten = match runner.schritt(&mut welt) {
            Ok(Abholung::Nachricht) => {
                pause = PAUSE_MIN;
                Duration::ZERO
            }
            Ok(Abholung::Leer) if runner.dienst_verbunden() => {
                pause = PAUSE_MIN;
                PAUSE_MIN
            }
            Ok(Abholung::OhneAusgang) => PAUSE_MIN,
            Ok(Abholung::Leer | Abholung::Netz) => {
                let jetzt = pause;
                pause = (pause * 2).min(PAUSE_MAX);
                jetzt
            }
            // An answer that failed its check had no effect; the loop waits as after a failure of the network (section 16).
            Ok(Abholung::Antwort) => {
                hinweis(Code::Antwort);
                let jetzt = pause;
                pause = (pause * 2).min(PAUSE_MAX);
                jetzt
            }
            Err(Ende::Zustand) => return Err(Code::Zustand),
            Err(Ende::Widerrufen) => return Err(nach_widerruf(&z)),
        };
        schlafen(warten, &stopp);
    }
    Ok(())
}

/// Sleeps `dauer` in slices of 100 ms, ending early after a signal.
fn schlafen(dauer: Duration, stopp: &AtomicBool) {
    let scheibe = Duration::from_millis(100);
    let mut rest = dauer;
    while !rest.is_zero() && !stopp.load(Ordering::SeqCst) {
        let jetzt = rest.min(scheibe);
        std::thread::sleep(jetzt);
        rest = rest.saturating_sub(jetzt);
    }
}

/// SIGTERM and SIGINT set the flag; the loop ends after the current step (section 3.2, step 10).
#[cfg(unix)]
fn signale() -> Result<Arc<AtomicBool>, Code> {
    let stopp = Arc::new(AtomicBool::new(false));
    for s in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(s, Arc::clone(&stopp)).map_err(|_| Code::Zustand)?;
    }
    Ok(stopp)
}

/// Under Windows the process of the person ends with the session of the sign-in; no console event is caught (OPEN in the
/// result of the build).
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps, reason = "the same signature as under Unix")]
fn signale() -> Result<Arc<AtomicBool>, Code> {
    Ok(Arc::new(AtomicBool::new(false)))
}

fn aufruf_stand() -> Result<(), Code> {
    let (k, z) = vorbereiten(false)?;
    let (bestand, _) = z
        .laden()
        .map_err(|_| Code::Zustand)?
        .ok_or(Code::NichtGekoppelt)?;
    let offen = bestand
        .vergaben
        .values()
        .filter(|e| e.ende.is_none())
        .count();
    let mut dienst = Dienstweg::neu(PathBuf::from(&k.dienst_socket));
    let sitzungen = dienst.liste().ok().map(|l| {
        l.iter()
            .filter(|s| {
                s.laeuft
                    && bestand
                        .vergaben
                        .values()
                        .any(|e| e.sitzung.as_deref() == Some(&s.id))
            })
            .count()
    });
    // `server_erreichbar` stays null: vergabe has no request without effect to ask with (OPEN in the result of the build).
    let zeile = json!({
        "gekoppelt": true,
        "server_erreichbar": null,
        "vergaben_offen": offen,
        "sitzungen": sitzungen,
    });
    let _ = writeln!(std::io::stdout(), "{zeile}");
    Ok(())
}

fn aufruf_entkoppeln() -> Result<(), Code> {
    let (_, z) = vorbereiten(false)?;
    // A message of the revocation to the assignment point has no form in contract vergabe (OPEN); the device forgets alone.
    // This removes the lock of a revocation as well.
    z.entkoppeln().map_err(|_| Code::Zustand)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io::Cursor;

    use super::{Befehl, befehl, code_lesen, plattform_gebaut, programm};
    use crate::codes::Code;

    const CODE: &str = "kc-abcdefghijklmnopqrstuvwxyz-0123456789abcdef0123456789abcdef";

    #[test]
    fn the_code_comes_on_stdin_and_never_as_an_argument() {
        assert_eq!(befehl(&["koppeln"]), Ok(Befehl::Koppeln));
        // Counter check: the old call with the code in the command line is refused with its own code, not taken.
        assert_eq!(
            befehl(&["koppeln", "--code", CODE]),
            Err(Code::CodeArgument)
        );
        let gleich = format!("--code={CODE}");
        assert_eq!(
            befehl(&["koppeln", gleich.as_str()]),
            Err(Code::CodeArgument)
        );
        assert_eq!(befehl(&["koppeln", CODE]), Err(Code::Aufruf));
        let alt = programm(&args(&["koppeln", "--code", CODE]));
        assert_eq!(alt, if plattform_gebaut() { 64 } else { 69 });
    }

    #[test]
    fn a_code_is_one_line_of_stdin() {
        for eingabe in [
            format!("{CODE}\n"),
            format!("{CODE}\r\n"),
            CODE.to_owned(),
            format!("{CODE}\nzweite Zeile\n"),
        ] {
            assert_eq!(
                code_lesen(Cursor::new(eingabe.into_bytes())).as_deref(),
                Ok(CODE)
            );
        }
        for eingabe in [
            String::new(),
            "\n".to_owned(),
            format!(" {CODE}\n"),
            format!("{CODE}x\n"),
            "k".repeat(300),
        ] {
            assert_eq!(
                code_lesen(Cursor::new(eingabe.into_bytes())),
                Err(Code::Aufruf)
            );
        }
    }

    fn args(teile: &[&str]) -> Vec<OsString> {
        std::iter::once("wb-runner")
            .chain(teile.iter().copied())
            .map(OsString::from)
            .collect()
    }

    #[test]
    fn version_and_unknown_calls() {
        assert_eq!(programm(&args(&["--version"])), 0);
        let unbekannt = programm(&args(&["laufen"]));
        assert_eq!(unbekannt, if plattform_gebaut() { 64 } else { 69 });
    }

    #[test]
    fn without_a_build_every_call_is_69() {
        if !plattform_gebaut() {
            for c in [
                &["dienst"][..],
                &["stand"],
                &["entkoppeln"],
                &["koppeln", "--code", "x"],
            ] {
                assert_eq!(programm(&args(c)), 69);
            }
        }
    }
}

#[cfg(all(test, unix))]
mod sperre {
    use super::{nach_widerruf, sperre_pruefen};
    use crate::ablage::{Geraeteschluessel, Zustandsordner};
    use crate::codes::Code;
    use crate::zustand::{Bestand, Kopplung};

    fn gekoppelt(z: &mut Zustandsordner) {
        let (seed, s) = Geraeteschluessel::erzeugen().expect("Zufall");
        let b = Bestand::neu(Kopplung {
            person: "ps_0123456789abcdef0123456789abcdef".into(),
            geraet: s.geraet(),
            server_schluessel: [3; 32],
            folge: 4,
        });
        z.kopplung_ablegen(&seed, &b).expect("gekoppelt");
    }

    /// Before the decision on signed answers `a_revocation_locks_the_folder_keeps_the_key_and_stops_every_start`: the key stayed
    /// after every `vg.widerrufen`, because the answer carried no signature (contract `runner`, sections 15 and 16).
    #[test]
    fn a_checked_revocation_removes_key_and_coupling_and_a_failed_removal_keeps_the_lock() {
        let p = std::env::temp_dir().join(format!("runner-programm-sperre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let mut z = Zustandsordner::oeffnen(&p, true).expect("angelegt");
        gekoppelt(&mut z);
        // Counter check: without the lock `koppeln` and `dienst` go on.
        assert_eq!(sperre_pruefen(&z), Ok(()));
        assert_eq!(nach_widerruf(&z), Code::Widerrufen);
        // Key, coupling, assignments and the lock are gone: the folder is not coupled and may be coupled anew.
        assert!(!z.hat_schluessel());
        assert!(z.laden().expect("lesbar").is_none());
        assert!(!p.join(crate::ablage::VERGABEN).exists());
        assert_eq!(sperre_pruefen(&z), Ok(()));
        // The removal fails: a folder stands where the file of the assignments was. The lock stays and stops every start.
        gekoppelt(&mut z);
        let vergaben = p.join(crate::ablage::VERGABEN);
        std::fs::remove_file(&vergaben).expect("Datei weg");
        std::fs::create_dir(&vergaben).expect("Ordner im Weg");
        assert_eq!(nach_widerruf(&z), Code::Widerrufen);
        assert!(z.gesperrt().expect("lesbar"));
        assert_eq!(sperre_pruefen(&z), Err(Code::Widerrufen));
        std::fs::remove_dir(&vergaben).expect("frei");
        z.entkoppeln().expect("entkoppelt");
        assert_eq!(sperre_pruefen(&z), Ok(()));
        std::fs::remove_dir_all(&p).expect("aufgeraeumt");
    }
}
