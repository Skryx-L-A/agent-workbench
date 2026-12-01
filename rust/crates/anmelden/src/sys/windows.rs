//! `werkbank-anmelden copilot [--neu]` under Windows (contract 9, section 3d): the process shell and the system form of
//! [`Welt`]. Every decision stands in [`crate::halterweg`]; this module only calls the system through `winsys`, `peerkanal` and
//! `std`, and holds no `unsafe`. It is built under Windows only and checked by the cross build and in the Windows VM.

use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peerkanal::{ClientVorgabe, Code, Erwartet, Kanalname, Sid};
use winsys::{Art, HilfsJob};

use crate::fehler::Fehler;
use crate::form::{CONFIG_GRENZE, config_hat_anmeldung};
use crate::halterweg::{
    DIENST, DURCHREICHEN, KANAL, Kindumgebung, Welt, ablauf, aufruf_lesen, finde, kindumgebung,
    konsole_signal, pfad_ohne_gh, rest_pid, wegwerf_name,
};

/// The folders below `%LOCALAPPDATA%` that hold the throw-away homes (contract 9, section 3d, step 5).
const WURZEL: [&str; 2] = ["agent-workbench", "anmelden"];

/// The time limit to reach the holder: waiting for a free instance and the answer to the hello.
const VERBINDEN_FRIST: Duration = Duration::from_secs(5);
/// The time limit of the answer line of the holder.
const ANTWORT_FRIST: Duration = Duration::from_secs(30);
/// How long the CLI gets after a console event before it is ended.
const NACHSPIELZEIT: Duration = Duration::from_secs(2);
/// Poll step of the wait loop.
const TAKT: Duration = Duration::from_millis(20);

/// The whole command under Windows. `main` has hardened the search for libraries before.
#[must_use]
pub fn lauf() -> ExitCode {
    // Step 0, before anything is read: no core image may hold the token (decision W7, result E5).
    if let Err(grund) = winsys::kernabbild_abschirmen() {
        let code = ausgeben(Fehler::Abschirmung);
        let _ = writeln!(
            std::io::stderr(),
            "werkbank-anmelden: {}: {}",
            grund.code(),
            grund.erklaerung()
        );
        return code;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let teile: Vec<&str> = args.iter().map(String::as_str).collect();
    // `--uebernehmen` is not part of the way under Windows (contract 9, section 3d, OPEN 12)
    let Ok((false, neu)) = aufruf_lesen(&teile) else {
        return ausgeben(Fehler::Aufruf);
    };
    if winsys::konsolenereignisse_fangen().is_err() {
        return ausgeben(Fehler::HeimNichtAnlegbar);
    }
    let Some(mut welt) = Fenster::neu() else {
        return ausgeben(Fehler::ZielNichtSchreibbar);
    };
    match ablauf(&mut welt, neu) {
        Ok(gespeichert) => {
            let _ = writeln!(std::io::stdout(), "Anmeldung gespeichert.");
            if !gespeichert.bund_geprueft {
                let _ = writeln!(
                    std::io::stderr(),
                    "Hinweis: Der Schluesselbund wurde nicht geprueft, weil secret-tool und security fehlen."
                );
            }
            ExitCode::SUCCESS
        }
        Err(fehler) => ausgeben(fehler),
    }
}

fn ausgeben(fehler: Fehler) -> ExitCode {
    let _ = std::io::stderr().write_all(fehler.zeile().as_bytes());
    ExitCode::from(fehler.exit())
}

/// The throw-away home of this run: its folder and the held handle of it (no deletion shared, so it is not renamed while held).
/// It is deleted when the value goes, on every way, also on a panic.
struct Wegwerf {
    pfad: PathBuf,
    griff: Option<File>,
}

impl Wegwerf {
    fn heim(&self) -> PathBuf {
        self.pfad.join("heim")
    }

    fn copilot_heim(&self) -> PathBuf {
        self.pfad.join("heim").join(".copilot")
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        // the own handle shares no deletion: it goes first
        drop(self.griff.take());
        let _ = winsys::eigen_loeschen(&self.pfad);
    }
}

/// The system under Windows.
struct Fenster {
    suchpfad: OsString,
    pathext: Option<OsString>,
    system_root: Option<OsString>,
    durchreichen: Vec<(OsString, OsString)>,
    echtes_copilot_heim: PathBuf,
    wegwerf: Option<Wegwerf>,
}

impl Fenster {
    /// The surroundings of the caller. `None` without `COPILOT_HOME` and `USERPROFILE` (as under Linux without `HOME`).
    fn neu() -> Option<Fenster> {
        let echtes = std::env::var_os("COPILOT_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".copilot"))
            })?;
        Some(Fenster {
            suchpfad: std::env::var_os("PATH").unwrap_or_default(),
            pathext: std::env::var_os("PATHEXT"),
            system_root: std::env::var_os("SystemRoot"),
            durchreichen: DURCHREICHEN
                .iter()
                .filter_map(|n| std::env::var_os(n).map(|v| (OsString::from(*n), v)))
                .collect(),
            echtes_copilot_heim: echtes,
            wegwerf: None,
        })
    }
}

/// `%LOCALAPPDATA%\agent-workbench\anmelden` as a path, without touching it.
fn wurzel_pfad() -> Option<PathBuf> {
    let basis = winsys::lokale_appdaten().ok()?;
    Some(WURZEL.iter().fold(basis, |p, t| p.join(t)))
}

/// The root of the throw-away homes, made where it is missing: `agent-workbench` must not be redirected (made as an own folder
/// when missing), `anmelden` is an own folder with the protected list of the person (made so when missing).
fn wurzel_anlegen() -> Option<PathBuf> {
    let basis = winsys::lokale_appdaten().ok()?;
    let werkbank = basis.join(WURZEL[0]);
    match winsys::nicht_umgelenkt_oeffnen(&werkbank, Art::Ordner) {
        Ok(_) => {}
        Err(winsys::Fehler::Fehlt) => drop(winsys::eigen_anlegen(&werkbank, Art::Ordner).ok()?),
        Err(_) => return None,
    }
    let wurzel = werkbank.join(WURZEL[1]);
    match winsys::eigen_oeffnen(&wurzel, Art::Ordner, false) {
        Ok(_) => {}
        Err(winsys::Fehler::Fehlt) => drop(winsys::eigen_anlegen(&wurzel, Art::Ordner).ok()?),
        Err(_) => return None,
    }
    // a folder made by another process at the same time is checked like an existing one
    winsys::eigen_oeffnen(&wurzel, Art::Ordner, false).ok()?;
    winsys::nicht_umgelenkt_oeffnen(&wurzel, Art::Ordner).ok()?;
    Some(wurzel)
}

/// A new own file with `inhalt`.
fn datei_anlegen(pfad: &Path, inhalt: &[u8]) -> Option<()> {
    let mut datei = winsys::eigen_anlegen(pfad, Art::Datei).ok()?;
    datei.write_all(inhalt).ok()?;
    datei.sync_all().ok()
}

/// Waits up to the grace time for the CLI (it got the console event itself), then ends it; always reaped. The job of the CLI
/// closes with `job`, and with it every process the CLI started (a `copilot.cmd` runs `node` below `cmd.exe`, and `kill` reaches
/// `cmd.exe` only).
fn beenden(mut job: HilfsJob) {
    let ende = Instant::now() + NACHSPIELZEIT;
    let mut beendet = false;
    while !beendet && ende.checked_duration_since(Instant::now()).is_some() {
        beendet = matches!(job.kind().try_wait(), Ok(Some(_)));
        if !beendet {
            std::thread::sleep(TAKT);
        }
    }
    if !beendet {
        let _ = job.kind().kill();
        let _ = job.kind().wait();
    }
    drop(job);
}

fn lesen_bis(pfad: &Path) -> std::io::Result<Vec<u8>> {
    let mut text = Vec::new();
    File::open(pfad)?
        .take(CONFIG_GRENZE)
        .read_to_end(&mut text)?;
    Ok(text)
}

impl Welt for Fenster {
    fn reste_raeumen(&mut self) -> Result<usize, Fehler> {
        // the search makes no folder: a missing or unreadable root has no left-overs
        let Some(wurzel) = wurzel_pfad() else {
            return Ok(0);
        };
        if winsys::eigen_oeffnen(&wurzel, Art::Ordner, false).is_err() {
            return Ok(0);
        }
        let Ok(eintraege) = std::fs::read_dir(&wurzel) else {
            return Ok(0);
        };
        let eigene = std::process::id();
        let mut n = 0;
        for eintrag in eintraege.flatten() {
            let name = eintrag.file_name();
            let Some(pid) = name.to_str().and_then(rest_pid) else {
                continue;
            };
            if pid != eigene && winsys::prozess_lebt(pid).unwrap_or(true) {
                continue;
            }
            let pfad = wurzel.join(&name);
            // a link, an entry of another owner and a folder without the own protected list are no left-over
            if winsys::eigen_oeffnen(&pfad, Art::Ordner, false).is_err() {
                continue;
            }
            winsys::eigen_loeschen(&pfad).map_err(|_| Fehler::RestNichtLoeschbar)?;
            n += 1;
        }
        Ok(n)
    }

    fn hinweis(&mut self, zeile: &str) {
        let _ = writeln!(std::io::stderr(), "{zeile}");
    }

    fn halter(&mut self, anfrage: &[u8]) -> Result<Vec<u8>, Fehler> {
        let name = Kanalname::neu(KANAL).map_err(|_| Fehler::HalterFehlt)?;
        let sid = Sid::dienst(DIENST).map_err(|_| Fehler::HalterFehlt)?;
        let vorgabe = ClientVorgabe {
            name,
            erwartet: Erwartet::Windows { sid },
            frist: VERBINDEN_FRIST,
            unix_ordner: None,
        };
        let mut verbindung = peerkanal::verbinden(&vorgabe).map_err(|e| match e.code {
            // the holder let the connection through and refused the hello: it does not take this account
            Code::Abgewiesen => Fehler::HalterAbgelehnt,
            _ => Fehler::HalterFehlt,
        })?;
        verbindung.lesefrist(Some(ANTWORT_FRIST));
        crate::halterweg::fragen(&mut verbindung, anfrage)
    }

    fn cli_finden(&mut self) -> Option<PathBuf> {
        finde(
            &self.suchpfad,
            self.pathext.as_deref(),
            "copilot",
            Path::is_file,
        )
    }

    fn heim_anlegen(&mut self) -> Result<(), Fehler> {
        let wurzel = wurzel_anlegen().ok_or(Fehler::HeimNichtAnlegbar)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let pfad = wurzel.join(wegwerf_name(std::process::id(), nanos));
        let griff =
            winsys::eigen_anlegen(&pfad, Art::Ordner).map_err(|_| Fehler::HeimNichtAnlegbar)?;
        let w = Wegwerf {
            pfad,
            griff: Some(griff),
        };
        let gebaut = winsys::eigen_anlegen(&w.heim(), Art::Ordner)
            .and_then(|_| winsys::eigen_anlegen(&w.copilot_heim(), Art::Ordner))
            .ok()
            .and_then(|_| {
                datei_anlegen(
                    &w.copilot_heim().join("settings.json"),
                    b"{\"storeTokenPlaintext\":true}\n",
                )
            });
        // on an error `w` goes here and deletes what was made
        gebaut.ok_or(Fehler::HeimNichtAnlegbar)?;
        self.wegwerf = Some(w);
        Ok(())
    }

    fn login(&mut self, cli: &Path) -> Result<(), Fehler> {
        let w = self.wegwerf.as_ref().ok_or(Fehler::HeimNichtAnlegbar)?;
        let (heim, copilot_heim) = (w.heim(), w.copilot_heim());
        let umgebung = kindumgebung(Kindumgebung {
            durchreichen: &self.durchreichen,
            heim: &heim,
            copilot_heim: &copilot_heim,
            pfad: pfad_ohne_gh(&self.suchpfad, self.pathext.as_deref(), Path::is_file),
            system_root: self.system_root.clone(),
            pathext: self.pathext.clone(),
        });
        let mut befehl = Command::new(cli);
        befehl
            .args(["login", "--device-code"])
            .env_clear()
            .envs(umgebung)
            .current_dir(&heim);
        // The CLI and every process it starts run in a job of their own with KILL_ON_JOB_CLOSE (decision of the orchestrator,
        // 01.12.2026): the job closes when `job` is dropped, also by a hard end of this process.
        let mut job = winsys::im_job_starten(&mut befehl).map_err(|_| Fehler::LoginAbgebrochen)?;
        let status = loop {
            if let Some(n) = self.signal() {
                beenden(job);
                return Err(Fehler::Signal(n));
            }
            match job.kind().try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(TAKT),
                Err(_) => {
                    beenden(job);
                    return Err(Fehler::LoginAbgebrochen);
                }
            }
        };
        // The CLI has ended; whatever it left running ends with its job, before the token is read.
        drop(job);
        if let Some(n) = self.signal() {
            return Err(Fehler::Signal(n));
        }
        if status.success() {
            Ok(())
        } else {
            Err(Fehler::LoginAbgebrochen)
        }
    }

    fn config_lesen(&mut self) -> Result<Vec<u8>, Fehler> {
        let w = self.wegwerf.as_ref().ok_or(Fehler::KeinToken)?;
        lesen_bis(&w.copilot_heim().join("config.json")).map_err(|_| Fehler::KeinToken)
    }

    fn heim_loeschen(&mut self) {
        drop(self.wegwerf.take());
    }

    fn signal(&mut self) -> Option<i32> {
        winsys::konsolenereignis().and_then(konsole_signal)
    }

    fn echtes_heim_pruefen(&mut self) -> Result<bool, Fehler> {
        if let Ok(text) = lesen_bis(&self.echtes_copilot_heim.join("config.json"))
            && config_hat_anmeldung(&text)
        {
            return Err(Fehler::EchteAnmeldung);
        }
        // whether copilot uses the credential manager under Windows is not measured (contract 9, OPEN 12): not asked
        Ok(false)
    }
}
