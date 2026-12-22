//! TR12: one child in a PTY, read by a thread, fed into a [`Raster`].

use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, SlavePty, native_pty_system};

use crate::abschluss::{Abschluss, Aktion, Prozessende};
use crate::ereignis::Ereignis;
use crate::raster::{GroesseUngueltig, Raster, groesse_gueltig};
use crate::schlange::Schlange;
#[cfg(windows)]
use crate::sys::{code_gesetzt, endcode, ende_endgueltig};

/// What went wrong while starting a child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    /// The size is outside 2 to 1000 columns and 1 to 1000 rows (TR13). Nothing was opened or started.
    GroesseUngueltig,
    /// The PTY or the child could not be opened or started; the text says why.
    Start(String),
}

impl fmt::Display for Fehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GroesseUngueltig => GroesseUngueltig.fmt(f),
            Self::Start(text) => f.write_str(text),
        }
    }
}

impl From<GroesseUngueltig> for Fehler {
    fn from(_: GroesseUngueltig) -> Self {
        Self::GroesseUngueltig
    }
}

impl std::error::Error for Fehler {}

/// Who asked for the end of the child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anstoss {
    /// Nobody: the child ends by itself (or not yet).
    Keiner,
    /// [`Kind::beenden`] ended the running child.
    Beenden,
}

/// How a child starts.
#[derive(Debug, Clone)]
pub struct Start {
    /// The program and its arguments.
    pub argv: Vec<String>,
    /// The environment of the child: exactly these variables and nothing else.
    pub env: Vec<(String, String)>,
    /// The working directory of the child. It must be a folder; if it is not, [`Kind::starten`] is an error (TR15).
    pub cwd: PathBuf,
    /// Columns of the PTY and of the screen.
    pub spalten: usize,
    /// Rows of the PTY and of the screen.
    pub zeilen: usize,
    /// Lines of scrollback.
    pub ruecklauf: usize,
}

/// A piece of what the reading thread saw.
enum Stueck {
    Daten(Vec<u8>),
    Ende,
}

/// The most pieces of output (each at most 4096 bytes, so at most 256 KiB) that wait between the reading thread and [`Kind::lies`].
const STUECKE_MAX: usize = 64;

/// How long the drop of a session waits for a killed child to end while it reads the output queue empty (a bound against a child that
/// cannot be ended; a killed child ends in milliseconds).
const DROP_FRIST: Duration = Duration::from_secs(10);

/// Only one `openpty` runs at a time. On macOS the call fails with an unknown error when several threads make it at once
/// (14 sessions started together lost about a third of the runs); sessions of one service start from several threads.
static OEFFNEN: Mutex<()> = Mutex::new(());

/// The size of the PTY. Sizes are 2 to 1000 columns and 1 to 1000 rows, so they fit in `u16`.
fn pty_groesse(spalten: usize, zeilen: usize) -> PtySize {
    PtySize {
        rows: u16::try_from(zeilen).unwrap_or(u16::MAX),
        cols: u16::try_from(spalten).unwrap_or(u16::MAX),
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// One session: a child in a PTY and the screen made from its output.
pub struct Kind {
    raster: Raster,
    /// The master of the PTY; `None` once the pseudo console was closed (A64, see `abschluss.rs`).
    master: Option<Box<dyn MasterPty + Send>>,
    schlange: Arc<Schlange>,
    empfaenger: Receiver<Stueck>,
    prozess: Box<dyn Child + Send + Sync>,
    /// The slave of the PTY, held by the carrier until it sees the end of the process (`SLAVE_HALTEN`: macOS); otherwise `None`.
    slave: Option<Box<dyn SlavePty + Send>>,
    ende: bool,
    /// A64: the end of the process under `ConPTY`, where the output does not end by itself.
    abschluss: Abschluss,
    /// A64: whether `lies` watches the process (`ENDE_BEOBACHTEN`: Windows). A field, so that a test under Linux reaches the wiring.
    beobachte_ende: bool,
    /// The last call of [`Kind::lies`] took a piece of output (it may have given no event).
    daten_gelesen: bool,
    /// Whether [`Kind::beenden`] ended the running child (under Windows the code of `Kindende` is then [`CODE_BEENDET`]).
    anstoss: Anstoss,
    leser: Option<JoinHandle<()>>,
}

impl Kind {
    /// Opens the PTY, starts the child with exactly `start.env` and a reading and a writing thread.
    ///
    /// # Errors
    /// The size is outside 2 to 1000 columns and 1 to 1000 rows ([`Fehler::GroesseUngueltig`]; checked first, so no PTY is
    /// opened, no child started and no size reaches the grid), or `cwd` is not a folder (TR15: no fall back to another
    /// folder), or the PTY could not be opened or the child could not be started.
    pub fn starten(start: Start) -> Result<Self, Fehler> {
        Self::starten_mit(start, VORSPANN_ERWARTEN, SLAVE_HALTEN, None)
    }

    /// [`Kind::starten`]; `vorspann` says whether the child starts behind the prelude of `ConPTY` (W7), `halten` whether the carrier holds
    /// the slave of the PTY until the end of the process ([`SLAVE_HALTEN`]). Parameters, so that a test under Linux reaches the wiring;
    /// `verzoegerung` lets the reading thread start late, as under load (tests only, otherwise `None`).
    fn starten_mit(
        start: Start,
        vorspann: bool,
        halten: bool,
        verzoegerung: Option<Duration>,
    ) -> Result<Self, Fehler> {
        let fehler = |e: &dyn fmt::Display| Fehler::Start(e.to_string());
        let Start {
            argv,
            env,
            cwd,
            spalten,
            zeilen,
            ruecklauf,
        } = start;
        // SECURITY (TR13): the size is checked before the PTY is opened and before the grid is made.
        if !groesse_gueltig(spalten, zeilen) {
            return Err(Fehler::GroesseUngueltig);
        }
        let mut raster = Raster::neu(spalten, zeilen, ruecklauf)?;
        let Some((programm, argumente)) = argv.split_first() else {
            return Err(Fehler::Start("argv ist leer".to_owned()));
        };
        // TR15: `portable-pty` starts the child in the home folder if `cwd` is not a folder; the carrier refuses instead.
        if !cwd.is_dir() {
            return Err(Fehler::Start(format!(
                "cwd ist kein Ordner: {}",
                cwd.display()
            )));
        }
        if vorspann {
            raster.vorspann_erwarten(programm);
        }
        let befehl = befehl_bauen(programm, argumente, &env, &cwd).map_err(Fehler::Start)?;
        let paar = {
            let _einer = OEFFNEN.lock().unwrap_or_else(PoisonError::into_inner);
            native_pty_system().openpty(pty_groesse(spalten, zeilen))
        }
        .map_err(|e| fehler(&e))?;
        let prozess = paar.slave.spawn_command(befehl).map_err(|e| fehler(&e))?;
        // macOS drops the output a child has not had read when it ends; the held slave keeps it (see `SLAVE_HALTEN`)
        let slave = halten.then_some(paar.slave);
        let mut leser = paar.master.try_clone_reader().map_err(|e| fehler(&e))?;
        let mut schreiber = paar.master.take_writer().map_err(|e| fehler(&e))?;
        // TR15: the writing thread takes the queue; `schreibe` never waits for the PTY. It ends when the queue is closed
        // (drop of the session) or a write fails; it is not joined, because a child that keeps the PTY open (a grandchild)
        // could hold it in `write`.
        let schlange = Arc::new(Schlange::default());
        {
            let schlange = Arc::clone(&schlange);
            std::thread::spawn(move || schlange.schreiben(&mut schreiber));
        }
        // The queue between the reading thread and `lies` has a limit: when nobody calls `lies`, the thread waits in `send`, the PTY
        // fills and the child waits in its `write`, as with any terminal. Without the limit the memory followed the speed of the
        // child (measured 21.12.2026: 197 MiB in 3 s of unread output; test `tests/last.rs`).
        let (sender, empfaenger) = sync_channel::<Stueck>(STUECKE_MAX);
        let faden = std::thread::spawn(move || {
            if let Some(pause) = verzoegerung {
                std::thread::sleep(pause);
            }
            let mut puffer = vec![0u8; 4096];
            loop {
                match leser.read(&mut puffer) {
                    Ok(0) | Err(_) => {
                        let _ = sender.send(Stueck::Ende);
                        return;
                    }
                    Ok(n) => {
                        if sender.send(Stueck::Daten(puffer[..n].to_vec())).is_err() {
                            return;
                        }
                    }
                }
            }
        });
        Ok(Self {
            raster,
            master: Some(paar.master),
            schlange,
            empfaenger,
            prozess,
            slave,
            ende: false,
            abschluss: Abschluss::default(),
            beobachte_ende: ENDE_BEOBACHTEN,
            daten_gelesen: false,
            anstoss: Anstoss::Keiner,
            leser: Some(faden),
        })
    }

    /// Waits up to `frist` for the next piece of output and returns its events. After the end of the output the child is
    /// waited for and `Kindende` follows the last output (TR2, TR12). The answers of the grid to device queries go back to
    /// the child (TR10). An empty result means: nothing came within `frist`, or the child has ended already.
    ///
    /// Under Windows (`ConPTY`) the output does not end when the child ends (A64): when nothing came within `frist`, the process is
    /// asked without waiting; if it has ended, the pseudo console is closed once, the rest of the output is read until the pipe
    /// ends, and only then `Kindende` follows. Under Linux and macOS nothing of this happens.
    pub fn lies(&mut self, frist: Duration) -> Vec<Ereignis> {
        self.daten_gelesen = false;
        if self.ende {
            return Vec::new();
        }
        match self.empfaenger.recv_timeout(frist) {
            Ok(Stueck::Daten(bytes)) => {
                self.daten_gelesen = true;
                let ereignisse = self.raster.bytes(&bytes);
                let antworten = self.raster.antworten();
                if !antworten.is_empty() {
                    let _ = self.schreibe(&antworten);
                }
                ereignisse
            }
            Ok(Stueck::Ende) | Err(RecvTimeoutError::Disconnected) => {
                self.slave = None;
                let aktion = self.abschluss_schritt(true);
                debug_assert_eq!(aktion, Aktion::Melden);
                self.ende = true;
                let beendet = self.anstoss == Anstoss::Beenden;
                let code = kindcode(self.prozess.as_mut(), beendet);
                // A64: closed before the end of the process, the code the program set counts (`abschluss.rs`)
                let code = self.abschluss.kindende_code(code);
                self.raster.kindende(code)
            }
            Err(RecvTimeoutError::Timeout) => {
                self.slave_nach_dem_ende_loslassen();
                if self.beobachte_ende {
                    let _ = self.abschluss_schritt(false);
                }
                Vec::new()
            }
        }
    }

    /// Drops the held slave of the PTY ([`SLAVE_HALTEN`]) once the process has ended (asked without waiting). From then on the carrier
    /// holds nothing of the PTY but the master, as on Linux: a grandchild that keeps the PTY open delays the end of the output, the
    /// carrier does not. Dropping it here, also before a late reading thread has read, is safe; why, see [`SLAVE_HALTEN`]. The status
    /// `try_wait` collects here stays in the child, so `Kindende` still carries the exit code.
    fn slave_nach_dem_ende_loslassen(&mut self) {
        if self.slave.is_some() && matches!(self.prozess.try_wait(), Ok(Some(_))) {
            self.slave = None;
        }
    }

    /// One step of the end logic (`abschluss.rs`) with the real process and master of this session.
    fn abschluss_schritt(&mut self, ausgabe_zu_ende: bool) -> Aktion {
        let mut quelle = Wirklich {
            prozess: self.prozess.as_mut(),
            master: &mut self.master,
        };
        self.abschluss
            .schritt(ausgabe_zu_ende, Instant::now(), &mut quelle)
    }

    /// `true` if the last call of [`Kind::lies`] took a piece of output, also when the piece gave no event (the bytes of an
    /// unfinished sequence give none until it ends). An empty result with `false` means: nothing was there.
    #[must_use]
    pub fn daten_gelesen(&self) -> bool {
        self.daten_gelesen
    }

    /// `true` once the output has ended and `Kindende` was reported.
    #[must_use]
    pub fn ist_zu_ende(&self) -> bool {
        self.ende
    }

    /// Queues the bytes for the PTY, unchanged and in order (the effect `pty` of the core), and returns at once; it never
    /// waits for the child (TR15). A thread of its own writes the queue to the PTY. The queue holds at most
    /// [`crate::SCHLANGE_MAX`] bytes, counting those the thread is writing.
    ///
    /// # Errors
    /// `WouldBlock` if the queue would hold more than [`crate::SCHLANGE_MAX`] bytes with these (nothing of them is queued; the
    /// child does not read its input); `BrokenPipe` if a write to the PTY failed earlier (the child is gone).
    pub fn schreibe(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.schlange.einreihen(bytes)
    }

    /// The effect `groessen` of the core: sets the size of the PTY (the child learns it from the system) and of the screen.
    ///
    /// # Errors
    /// The size is outside 2 to 1000 columns and 1 to 1000 rows. The PTY keeps its old size then, and so does the screen.
    pub fn groesse(
        &mut self,
        spalten: usize,
        zeilen: usize,
    ) -> Result<Vec<Ereignis>, GroesseUngueltig> {
        // SECURITY (TR13): the size is checked before the PTY size is set, so a refused size changes neither the PTY nor the grid.
        if !groesse_gueltig(spalten, zeilen) {
            return Err(GroesseUngueltig);
        }
        if let Some(master) = &self.master {
            let _ = master.resize(pty_groesse(spalten, zeilen));
        }
        self.raster.groesse(spalten, zeilen)
    }

    /// Gives the carrier back once `Kindende` was reported: closes the queue (the writing thread ends with its copy of the master),
    /// drops the master of the PTY and joins the reading thread, which has ended with the output. The screen, the process id
    /// and the end stay; a size still changes the screen, bytes are refused with `BrokenPipe`. Before the end it does
    /// nothing, so a running child keeps its PTY. Can be called again.
    pub fn freigeben(&mut self) {
        if !self.ende {
            return;
        }
        self.schlange.schliessen();
        self.master.take();
        if let Some(faden) = self.leser.take() {
            let _ = faden.join();
        }
    }

    /// `true` once [`Kind::freigeben`] gave the PTY back.
    #[must_use]
    pub fn freigegeben(&self) -> bool {
        self.ende && self.master.is_none() && self.leser.is_none()
    }

    /// A64 (Nachtrag 02.12.2026): `true` if the pseudo console was closed because the exit code of the child stayed set for the deadline
    /// (1 s) while its process object was not signaled. `Kindende` then carries the code the program set itself. Under Linux and macOS
    /// always `false`.
    #[must_use]
    pub fn konsole_frist(&self) -> bool {
        self.abschluss.frist_gegriffen()
    }

    /// The screen made from the output so far.
    #[must_use]
    pub fn raster(&self) -> &Raster {
        &self.raster
    }

    /// The process id of the child.
    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.prozess.process_id()
    }

    /// Ends the child if it still runs, through `ChildKiller::kill` of `portable-pty` 0.9.0, and returns without waiting for the end of
    /// the output: `Kindende` follows through [`Kind::lies`] as for any other end. A child that has ended already, or whose output has
    /// ended, is left alone.
    ///
    /// - Unix (`lib.rs:340-373`, the child is a `std::process::Child`): SIGHUP, then up to 200 ms of asking, then SIGKILL; the call waits
    ///   for these 200 ms at most. `Kindende` carries 128 plus the signal, as always (129 or 137).
    /// - Windows (`win/mod.rs:41-57`): `TerminateProcess` with the code 1; no child can refuse it. `Kindende` then carries
    ///   [`CODE_BEENDET`] (129, as for SIGHUP), so that an end asked for looks the same on every system. A child that ends by itself with
    ///   the code 1 at the very moment of this call is reported with 129 as well; the case is not told apart.
    ///
    /// # Errors
    /// The signal could not be sent (Unix). `portable-pty` gives no error from `TerminateProcess` under Windows.
    pub fn beenden(&mut self) -> std::io::Result<()> {
        if self.ende || matches!(self.prozess.try_wait(), Ok(Some(_))) {
            return Ok(());
        }
        self.anstoss = Anstoss::Beenden;
        self.prozess.kill()
    }

    /// Whether the process of the child has ended (Windows), asked without waiting (`Child::try_wait`, under Windows
    /// `GetExitCodeProcess`); `Kindende` may not have come yet. For the service, when the child cannot join its job.
    #[cfg(windows)]
    #[must_use]
    pub fn prozess_beendet(&mut self) -> bool {
        matches!(self.prozess.try_wait(), Ok(Some(_)))
    }

    /// The handle of the process of the child (Windows), for a job object of the service. It stays valid as long as this value lives,
    /// also after the end of the child: `portable-pty` closes it on drop.
    #[cfg(windows)]
    #[must_use]
    pub fn prozess_griff(&self) -> Option<std::os::windows::io::RawHandle> {
        self.prozess.as_raw_handle()
    }
}

/// The code of `Kindende` for a child that [`Kind::beenden`] ended under Windows: 128 plus 1, the code of an end by SIGHUP on Unix
/// (TR12). `TerminateProcess` of `portable-pty` leaves the code 1, which a child could also give by itself.
pub const CODE_BEENDET: u32 = 129;

/// The code `TerminateProcess` of `portable-pty` 0.9.0 gives (`win/mod.rs:43`).
const CODE_TERMINATE: u32 = 1;

/// The code of `Kindende` from the exit code: under Windows a child ended by [`Kind::beenden`] has [`CODE_BEENDET`]; otherwise the
/// code stays. A parameter for the system, so that a test under Linux reaches the rule.
fn code_nach_beenden(code: u32, beendet: bool, windows: bool) -> u32 {
    if windows && beendet && code == CODE_TERMINATE {
        CODE_BEENDET
    } else {
        code
    }
}

/// Whether the carrier holds the slave of the PTY until it sees the end of the process: macOS. There the output a child wrote and the
/// master has not read yet is dropped when the child ends and nothing else holds the slave (measured 09.12.2026 on macOS 27.2: the
/// reading thread started 1 s after the start of the child `tr --kind umgebung_alle`, which wrote 37 bytes and ended at once; 10 of 10
/// runs read 0 bytes, with the slave held 10 of 10 read all 37; children started through `/bin/sh` kept their output also without it).
///
/// Why the carrier may drop the slave as soon as `try_wait` reports the end (`slave_nach_dem_ende_loslassen`, about 50 ms after it,
/// possibly before a late reading thread has read anything): macOS drops the output at the end of the child, when nothing else holds
/// the slave then, not at a later last close of the slave. With the slave held, the end of the child itself waits until the master has
/// read its output (measured: `wait` returned only after the late reading thread had read, at 200, 1000 and 3000 ms), so the end the
/// carrier sees comes after the output is safe. `spaet_gelesene_ausgabe_eines_sofort_endenden_kindes_geht_nicht_verloren` shows it
/// with a reading thread 1 s late. Dropping the slave later is not needed, and dropping it before the end of the process loses the
/// output again. Linux and Windows keep their output; there the slave is closed right after the start.
const SLAVE_HALTEN: bool = cfg!(target_os = "macos");

/// A64: where the output does not end when the child ends, the session watches the process itself. That is `ConPTY` (Windows); under Unix
/// the reading of the output ends with the child.
const ENDE_BEOBACHTEN: bool = cfg!(windows);

/// W7: whether the child starts behind the prelude of `ConPTY` (Windows), whose title the carrier does not report (`vorspann.rs`).
const VORSPANN_ERWARTEN: bool = cfg!(windows);

/// The real side of the session for the end logic (`abschluss.rs`): the process of the child and the master of the PTY.
struct Wirklich<'a> {
    prozess: &'a mut (dyn Child + Send + Sync),
    master: &'a mut Option<Box<dyn MasterPty + Send>>,
}

impl Prozessende for Wirklich<'_> {
    /// Asks without waiting whether the process has ended for good. Windows (A64, Nachtrag 02.12.2026): only when its process object is
    /// signaled (`sys::windows::ende_endgueltig`); a set exit code is not enough. Unix: `Child::try_wait` (`waitpid` without waiting).
    fn beendet(&mut self) -> bool {
        #[cfg(windows)]
        {
            ende_endgueltig(self.prozess)
        }
        #[cfg(not(windows))]
        {
            matches!(self.prozess.try_wait(), Ok(Some(_)))
        }
    }

    /// The exit code once it is set while the process has not ended for good. Windows: `GetExitCodeProcess` (`sys::windows::code_gesetzt`),
    /// which gives it also while `ExitProcess` runs. Unix: never; there a set code means the end (`beendet`), so the deadline does not apply.
    fn code(&mut self) -> Option<u32> {
        #[cfg(windows)]
        {
            code_gesetzt(self.prozess)
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    /// Dropping the master closes the pseudo console under Windows (`portable-pty` 0.9.0, `win/psuedocon.rs:73-77`).
    fn schliessen(&mut self) {
        self.master.take();
    }
}

/// The command of the child: the program, its arguments and exactly `env` as the environment (TR12, TR15).
///
/// `portable-pty` clears the environment of the child and then always sets `SHELL` (`cmdbuilder.rs`, `as_command`: the
/// shell of the passwd database if `env` has none), and there is no call that leaves it out. So, if `env` has no `SHELL`,
/// the child starts as `env -u SHELL <program> <arguments>`: `env` removes the variable and replaces itself by the
/// program (the process id, the session and the PTY stay the same). The program is searched here the way `portable-pty`
/// searches it, so that a missing program is still an error of the start; `argv[0]` of the child is then its absolute path.
// Only the search on Unix can fail; elsewhere the result is always `Ok`, and one signature serves both systems.
#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps))]
fn befehl_bauen(
    programm: &str,
    argumente: &[String],
    env: &[(String, String)],
    cwd: &std::path::Path,
) -> Result<CommandBuilder, String> {
    #[cfg(unix)]
    let mut befehl = if env.iter().any(|(name, _)| name == "SHELL") {
        CommandBuilder::new(programm)
    } else {
        let pfad = crate::programm::finden(programm, env, cwd)?;
        let pfad = pfad.to_string_lossy().into_owned();
        // `env` takes a word with `=` for a variable to set
        if pfad.contains('=') {
            return Err(format!("Programmpfad mit '=': {pfad}"));
        }
        let mut befehl = CommandBuilder::new("/usr/bin/env");
        befehl.args(["-u", "SHELL", pfad.as_str()]);
        befehl
    };
    // no `SHELL` is added to the environment on this system
    #[cfg(not(unix))]
    let mut befehl = CommandBuilder::new(programm);
    befehl.args(argumente);
    befehl.env_clear();
    for (name, wert) in env {
        befehl.env(name, wert);
    }
    befehl.cwd(cwd);
    Ok(befehl)
}

/// Waits for the child and gives the code `Kindende` carries (TR12): the exit code, or 128 plus the number of the signal that
/// ended the child (decision of 19.11.2026). The number comes from the wait status itself (`WIFSIGNALED`, `WTERMSIG`), not
/// from the text `portable-pty` makes of it, which differs from system to system. `portable-pty` keeps only that text, so
/// the child is taken back as the `std::process::Child` it is on Unix and waited for there. A wait that fails gives 255.
/// Under Windows the exit code is the code, except after [`Kind::beenden`] (see [`code_nach_beenden`]); it is read only once the process
/// has ended for good (`sys::windows::endcode`; fail closed: 255 if it has not within a deadline, never a code it might still replace).
fn kindcode(prozess: &mut (dyn Child + Send + Sync), beendet: bool) -> u32 {
    #[cfg(unix)]
    if let Some(kind) = (&mut *prozess as &mut dyn Child).downcast_mut::<std::process::Child>() {
        use std::os::unix::process::ExitStatusExt;
        return kind.wait().map_or(255, |status| match status.signal() {
            Some(signal) => 128 + u32::try_from(signal).unwrap_or(127),
            None => status
                .code()
                .and_then(|code| u32::try_from(code).ok())
                .unwrap_or(255),
        });
    }
    #[cfg(windows)]
    let code = endcode(prozess);
    #[cfg(not(windows))]
    let code = prozess.wait().map_or(255, |status| status.exit_code());
    code_nach_beenden(code, beendet, cfg!(windows))
}

impl Drop for Kind {
    /// Ends a child that still runs and collects it, so that no process stays behind.
    fn drop(&mut self) {
        self.schlange.schliessen();
        if self.ende {
            if let Some(faden) = self.leser.take() {
                let _ = faden.join();
            }
        } else {
            let _ = self.prozess.kill();
            // A killed child that waits in a `write` to a full PTY does not end under macOS until the output drains, and the reading
            // thread (limit of the queue, see `STUECKE_MAX`) waits for room in the queue: a plain `wait` would wait for ever. So the
            // queue is read empty while the child is collected, at most `DROP_FRIST`; after that the child is left (not collected).
            self.slave = None;
            let frist = Instant::now() + DROP_FRIST;
            loop {
                match self.prozess.try_wait() {
                    Ok(None) if Instant::now() < frist => {
                        while self.empfaenger.try_recv().is_ok() {}
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    _ => break,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;
    #[cfg(unix)]
    use std::sync::mpsc::channel;

    #[cfg(unix)]
    fn start(argv: &[&str]) -> Start {
        Start {
            argv: argv.iter().map(|a| (*a).to_owned()).collect(),
            env: Vec::new(),
            cwd: PathBuf::from("/"),
            spalten: 20,
            zeilen: 5,
            ruecklauf: 10,
        }
    }

    /// The program `true`: `/bin/true` on Linux, only `/usr/bin/true` on macOS. On Linux this is the same binary as before
    /// (`/bin` is `/usr/bin` with merged folders, and without them `/bin/true` is taken).
    #[cfg(unix)]
    fn wahr() -> &'static str {
        ["/bin/true", "/usr/bin/true"]
            .into_iter()
            .find(|pfad| std::path::Path::new(pfad).is_file())
            .expect("true is installed in /bin or /usr/bin")
    }

    #[cfg(unix)]
    #[test]
    fn ein_laufender_prozess_wird_nicht_geschlossen_und_ein_beendeter_genau_einmal() {
        let mut laeuft = Kind::starten(start(&["/bin/sleep", "60"])).expect("sleep starts");
        assert_eq!(laeuft.abschluss_schritt(false), Aktion::Warten);
        assert_eq!(laeuft.abschluss_schritt(false), Aktion::Warten);
        // past the deadline after a code: a running child has no code, so nothing closes
        std::thread::sleep(crate::abschluss::NACHLAUF_FRIST + Duration::from_millis(200));
        assert_eq!(laeuft.abschluss_schritt(false), Aktion::Warten);
        assert!(laeuft.master.is_some(), "a running child keeps its PTY");
        assert!(!laeuft.konsole_frist());

        let mut kurz = Kind::starten(start(&[wahr()])).expect("true starts");
        let frist = Instant::now() + Duration::from_secs(10);
        let mut aktion = kurz.abschluss_schritt(false);
        while aktion == Aktion::Warten {
            assert!(Instant::now() < frist, "the process did not end");
            std::thread::sleep(Duration::from_millis(10));
            aktion = kurz.abschluss_schritt(false);
        }
        assert_eq!(aktion, Aktion::Schliessen);
        assert!(
            kurz.master.is_none(),
            "the master is dropped: the pseudo console closes"
        );
        assert_eq!(kurz.abschluss_schritt(false), Aktion::Warten, "closed once");
        // the end of the output is reported without asking the process or closing anything
        assert_eq!(kurz.abschluss_schritt(true), Aktion::Melden);
    }

    #[cfg(unix)]
    #[test]
    fn nach_dem_schliessen_gibt_groesse_keinen_fehler_und_aendert_das_raster() {
        let mut kind = Kind::starten(start(&[wahr()])).expect("true starts");
        let frist = Instant::now() + Duration::from_secs(10);
        while kind.abschluss_schritt(false) == Aktion::Warten {
            assert!(Instant::now() < frist, "the process did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(kind.groesse(30, 7).is_ok());
        assert_eq!(kind.raster().groesse_jetzt(), (30, 7));
    }

    /// The wiring of `lies` with the end logic, as it runs under `ConPTY`, where the output stays open after the child has ended. Under
    /// Linux the output ends with the session leader (the terminal is hung up), so the open output is made by hand: the channel of the
    /// reading thread is replaced by one whose sender this test keeps. The shell ends with 3; `lies` (watching switched on) closes the
    /// pseudo console; `Kindende` does not come while the output is open; when the output ends, `Kindende` follows with code 3.
    #[cfg(unix)]
    #[test]
    fn lies_schliesst_und_meldet_kindende_erst_nach_dem_ende_der_ausgabe() {
        let mut kind = Kind::starten(start(&["/bin/sh", "-c", "exit 3"])).expect("sh starts");
        // the real reading thread ends on its own (it sees the hang-up); this channel stays open like the pipe of `ConPTY`
        let (sender, empfaenger) = channel::<Stueck>();
        kind.empfaenger = empfaenger;
        kind.beobachte_ende = true;
        let mut ereignisse = Vec::new();
        let frist = Instant::now() + Duration::from_secs(10);
        while kind.master.is_some() {
            assert!(Instant::now() < frist, "the pseudo console was not closed");
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
        }
        // the process has ended and the console is closed, but the output is still open: no `Kindende`
        for _ in 0..4 {
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
        }
        assert!(
            !kind.ist_zu_ende(),
            "Kindende must wait for the end of the output"
        );
        assert!(
            !ereignisse
                .iter()
                .any(|e| matches!(e, Ereignis::Kindende { .. })),
            "{ereignisse:?}"
        );
        // the rest of the output comes, then the pipe ends: now `Kindende` follows, once, with the code of the process
        sender
            .send(Stueck::Daten(b"rest\r\n".to_vec()))
            .expect("the channel is open");
        sender.send(Stueck::Ende).expect("the channel is open");
        let frist = Instant::now() + Duration::from_secs(10);
        while !kind.ist_zu_ende() {
            assert!(
                Instant::now() < frist,
                "Kindende did not follow the end of the output"
            );
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
        }
        let kindende: Vec<&Ereignis> = ereignisse
            .iter()
            .filter(|e| matches!(e, Ereignis::Kindende { .. }))
            .collect();
        assert_eq!(kindende.len(), 1, "{ereignisse:?}");
        assert!(
            matches!(kindende[0], Ereignis::Kindende { code: 3 }),
            "{kindende:?}"
        );
        assert!(
            kind.raster().zeilen().join(" ").contains("rest"),
            "the rest of the output reached the screen before the end"
        );
        assert!(
            !kind.konsole_frist(),
            "the process ended for good: no deadline"
        );
    }

    /// The wiring of the deadline (Nachtrag 02.12.2026): when the deadline closed the pseudo console, `Kindende` carries the code the
    /// program set (here 0, seen before the close) and not the code of the ended process (3), and `konsole_frist` says so. Under Unix the
    /// deadline never closes by itself, so the end logic starts in that state.
    #[cfg(unix)]
    #[test]
    fn nach_der_frist_traegt_kindende_den_eigenen_code_und_konsole_frist_ist_wahr() {
        let mut kind = Kind::starten(start(&["/bin/sh", "-c", "exit 3"])).expect("sh starts");
        kind.abschluss = Abschluss::nach_frist(0);
        assert!(kind.konsole_frist());
        let mut ereignisse = Vec::new();
        let frist = Instant::now() + Duration::from_secs(10);
        while !kind.ist_zu_ende() {
            assert!(Instant::now() < frist, "Kindende did not come");
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
        }
        assert!(
            ereignisse
                .iter()
                .any(|e| matches!(e, Ereignis::Kindende { code: 0 })),
            "{ereignisse:?}"
        );
        assert!(kind.konsole_frist());
    }

    #[cfg(unix)]
    #[test]
    fn ohne_beobachten_bleibt_das_verhalten_unter_unix_wie_vorher() {
        // Linux and macOS: the output ends with the child; the console is not closed by the end logic, `Kindende` follows the output
        let mut kind =
            Kind::starten(start(&["/bin/sh", "-c", "echo fertig; exit 4"])).expect("sh starts");
        assert!(!kind.beobachte_ende || cfg!(windows));
        let mut ereignisse = Vec::new();
        let frist = Instant::now() + Duration::from_secs(10);
        while !kind.ist_zu_ende() {
            assert!(Instant::now() < frist, "Kindende did not come");
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
        }
        assert!(kind.master.is_some(), "nothing closed the console");
        assert!(!kind.konsole_frist(), "no deadline under Unix");
        assert!(
            ereignisse
                .iter()
                .any(|e| matches!(e, Ereignis::Kindende { code: 4 })),
            "{ereignisse:?}"
        );
    }

    /// P26: `freigeben` does nothing while the child runs; after `Kindende` it drops the master and joins the reading thread. The
    /// screen stays, a size changes the screen, bytes are refused, and a second call changes nothing.
    #[cfg(unix)]
    #[test]
    fn freigeben_erst_nach_dem_ende_und_das_bild_bleibt() {
        let mut laeuft = Kind::starten(start(&["/bin/sleep", "60"])).expect("sleep starts");
        laeuft.freigeben();
        assert!(laeuft.master.is_some() && laeuft.leser.is_some());
        assert!(!laeuft.freigegeben());
        assert!(laeuft.schreibe(b"x").is_ok(), "a running child takes bytes");

        let mut kind =
            Kind::starten(start(&["/bin/sh", "-c", "echo fertig; exit 5"])).expect("sh starts");
        let frist = Instant::now() + Duration::from_secs(10);
        while !kind.ist_zu_ende() {
            assert!(Instant::now() < frist, "Kindende did not come");
            let _ = kind.lies(Duration::from_millis(50));
        }
        kind.freigeben();
        assert!(kind.freigegeben());
        assert!(kind.master.is_none() && kind.leser.is_none());
        assert!(kind.raster().zeilen().join(" ").contains("fertig"));
        assert_eq!(
            kind.schreibe(b"x").map_err(|e| e.kind()),
            Err(std::io::ErrorKind::BrokenPipe)
        );
        assert!(kind.groesse(30, 7).is_ok());
        assert_eq!(kind.raster().groesse_jetzt(), (30, 7));
        kind.freigeben();
        assert!(kind.freigegeben());
        assert_eq!(kind.lies(Duration::ZERO), Vec::<Ereignis>::new());
        assert!(kind.pid().is_some());
    }

    /// Waits for `Kindende` and gives its code.
    #[cfg(unix)]
    fn kindende_code(kind: &mut Kind) -> u32 {
        let frist = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(Instant::now() < frist, "Kindende did not come");
            for e in kind.lies(Duration::from_millis(50)) {
                if let Ereignis::Kindende { code } = e {
                    return code;
                }
            }
        }
    }

    /// `beenden` ends a running child: SIGHUP gives 129; a child that ignores SIGHUP gets SIGKILL after the grace of `portable-pty`
    /// (137). `Kindende` follows through `lies`.
    #[cfg(unix)]
    #[test]
    fn beenden_endet_das_kind_mit_sighup_und_wer_es_ignoriert_mit_sigkill() {
        let mut kind = Kind::starten(start(&["/bin/sleep", "60"])).expect("sleep starts");
        let t0 = Instant::now();
        kind.beenden().expect("the signal is sent");
        assert!(
            t0.elapsed() < Duration::from_secs(2),
            "beenden does not wait long"
        );
        assert_eq!(kindende_code(&mut kind), 129);

        let mut stur = Kind::starten(start(&[
            "/bin/sh",
            "-c",
            "trap '' HUP; echo bereit; while :; do sleep 1; done",
        ]))
        .expect("sh starts");
        // the trap is set before `bereit` is written
        let frist = Instant::now() + Duration::from_secs(10);
        while !stur.raster().zeilen().join(" ").contains("bereit") {
            assert!(Instant::now() < frist, "sh did not get ready");
            let _ = stur.lies(Duration::from_millis(50));
        }
        stur.beenden().expect("the signal is sent");
        assert_eq!(kindende_code(&mut stur), 137);
    }

    /// `beenden` after the end changes nothing: no signal, the code stays, a second call is no error.
    #[cfg(unix)]
    #[test]
    fn beenden_nach_dem_ende_laesst_den_code() {
        let mut kind = Kind::starten(start(&["/bin/sh", "-c", "exit 6"])).expect("sh starts");
        assert_eq!(kindende_code(&mut kind), 6);
        assert!(kind.beenden().is_ok());
        assert_eq!(
            kind.anstoss,
            Anstoss::Keiner,
            "an ended child is not marked"
        );
        assert!(kind.beenden().is_ok());
    }

    /// The code rule of Windows: only a child ended by `beenden` with the code of `TerminateProcess` gets 129; under Unix nothing changes.
    #[test]
    fn der_code_nach_beenden_ist_nur_unter_windows_129() {
        use super::{CODE_BEENDET, code_nach_beenden};
        assert_eq!(code_nach_beenden(1, true, true), CODE_BEENDET);
        assert_eq!(CODE_BEENDET, 129);
        assert_eq!(code_nach_beenden(1, false, true), 1);
        assert_eq!(code_nach_beenden(0, true, true), 0);
        assert_eq!(code_nach_beenden(7, true, true), 7);
        assert_eq!(code_nach_beenden(1, true, false), 1);
    }

    /// The wiring of the prelude rule (W7): with `vorspann` on, the first title that names the started program is dropped; with it off
    /// (Linux, macOS) it stays an event. The child writes the title of its own path first, then one title of its own.
    #[cfg(unix)]
    #[test]
    fn starten_mit_vorspann_verwirft_den_ersten_titel_mit_dem_pfad_und_ohne_bleibt_er_ein_ereignis()
    {
        let alle = |vorspann: bool| {
            let mut kind = Kind::starten_mit(
                start(&[
                    "/bin/sh",
                    "-c",
                    "printf '\\033]0;/bin/sh\\007\\033]0;eigen\\007'",
                ]),
                vorspann,
                SLAVE_HALTEN,
                None,
            )
            .expect("sh starts");
            let mut texte = Vec::new();
            let frist = Instant::now() + Duration::from_secs(10);
            while !kind.ist_zu_ende() {
                assert!(Instant::now() < frist, "Kindende did not come");
                for e in kind.lies(Duration::from_millis(50)) {
                    if let Ereignis::Titel { text } = e {
                        texte.push(text);
                    }
                }
            }
            (texte, kind.raster().titel().map(str::to_owned))
        };
        assert_eq!(
            alle(true),
            (vec!["eigen".to_owned()], Some("eigen".to_owned()))
        );
        assert_eq!(
            alle(false),
            (
                vec!["/bin/sh".to_owned(), "eigen".to_owned()],
                Some("eigen".to_owned())
            )
        );
        assert_eq!(VORSPANN_ERWARTEN, cfg!(windows));
    }

    /// The child of [`spaet_gelesene_ausgabe_eines_sofort_endenden_kindes_geht_nicht_verloren`]: this test binary itself, started with
    /// `TRAEGER_SPAETKIND` set, writes one line and ends at once. In an ordinary run of the tests it does nothing.
    #[cfg(unix)]
    #[test]
    fn spaetkind() {
        if std::env::var_os("TRAEGER_SPAETKIND").is_some() {
            use std::io::Write;
            let mut aus = std::io::stdout().lock();
            let _ = aus.write_all(b"\r\nAUSGABE\r\n");
            let _ = aus.flush();
            std::process::exit(0);
        }
    }

    /// The output of a child that ends at once, read late: the reading thread starts 1 s after the start, as under load. Under macOS
    /// the carrier holds the slave (`SLAVE_HALTEN`), so the output is not lost; without it, it is (measured 09.12.2026, see
    /// `SLAVE_HALTEN`). Under Linux the output stays anyway. The child is this test binary ([`spaetkind`]), started directly with
    /// `SHELL` in its environment, as the child `tr` of the cases: on macOS the loss was measured with such a program, not with `/bin/sh`.
    #[cfg(unix)]
    #[test]
    fn spaet_gelesene_ausgabe_eines_sofort_endenden_kindes_geht_nicht_verloren() {
        let exe = std::env::current_exe().expect("own path");
        let exe = exe.to_str().expect("own path in UTF-8");
        let mut st = start(&[exe, "--exact", "kind::tests::spaetkind", "--nocapture"]);
        st.env = vec![
            ("SHELL".to_owned(), "/bin/sh".to_owned()),
            ("TRAEGER_SPAETKIND".to_owned(), "1".to_owned()),
        ];
        st.zeilen = 40;
        let mut kind = Kind::starten_mit(st, false, SLAVE_HALTEN, Some(Duration::from_secs(1)))
            .expect("the child starts");
        let frist = Instant::now() + Duration::from_secs(15);
        while !kind.ist_zu_ende() {
            assert!(Instant::now() < frist, "Kindende did not come");
            kind.lies(Duration::from_millis(50));
        }
        let zeilen = kind.raster().zeilen();
        assert!(
            zeilen.iter().any(|z| z.trim_end() == "AUSGABE"),
            "the output of the child was lost: {zeilen:?}"
        );
        assert!(
            kind.slave.is_none(),
            "after the end the carrier holds no slave"
        );
    }

    /// The exit code after the held slave was dropped in the time-out branch of `lies`: there `try_wait` collects the status before the
    /// output ends (the reading thread starts 1 s late), and `Kindende` must still carry the code 3.
    #[cfg(unix)]
    #[test]
    fn nach_dem_loslassen_im_zeitzweig_traegt_kindende_den_exitcode() {
        let mut kind = Kind::starten_mit(
            start(&["/bin/sh", "-c", "exit 3"]),
            false,
            true,
            Some(Duration::from_secs(1)),
        )
        .expect("sh starts");
        let mut ereignisse = Vec::new();
        let mut vor_dem_ende_losgelassen = false;
        let frist = Instant::now() + Duration::from_secs(15);
        while !kind.ist_zu_ende() {
            assert!(Instant::now() < frist, "Kindende did not come");
            ereignisse.extend(kind.lies(Duration::from_millis(50)));
            if kind.slave.is_none() && !kind.ist_zu_ende() {
                vor_dem_ende_losgelassen = true;
            }
        }
        assert!(
            vor_dem_ende_losgelassen,
            "the time-out branch did not drop the slave before the end of the output"
        );
        let kindende: Vec<&Ereignis> = ereignisse
            .iter()
            .filter(|e| matches!(e, Ereignis::Kindende { .. }))
            .collect();
        assert!(
            matches!(kindende[..], [Ereignis::Kindende { code: 3 }]),
            "{ereignisse:?}"
        );
    }

    /// A held slave stays while the child runs (`slave_nach_dem_ende_loslassen` asks the process; a running one keeps it).
    #[cfg(unix)]
    #[test]
    fn ein_laufendes_kind_behaelt_den_gehaltenen_slave() {
        let mut kind = Kind::starten_mit(start(&["/bin/sleep", "60"]), false, true, None)
            .expect("sleep starts");
        for _ in 0..4 {
            kind.lies(Duration::from_millis(50));
        }
        assert!(kind.slave.is_some(), "a running child keeps the held slave");
    }

    /// A grandchild keeps the PTY open after the child has ended: it ignores SIGHUP and sleeps 2 s. With the slave held (the build of
    /// macOS) and without it (the build of Linux, and macOS before 09.12.2026), `Kindende` comes at most 5 s after the end of the child,
    /// and the carrier then holds no slave. The held slave is dropped as soon as `lies` sees the end of the process, so it never holds the
    /// output open longer than the grandchild does.
    #[cfg(unix)]
    #[test]
    fn haelt_ein_enkel_die_pty_kommt_kindende_hoechstens_5_s_nach_dem_ende_des_kindes() {
        for halten in [true, false] {
            let mut kind = Kind::starten_mit(
                start(&[
                    "/bin/sh",
                    "-c",
                    "trap \x27\x27 HUP; /bin/sleep 2 & printf kind",
                ]),
                false,
                halten,
                None,
            )
            .expect("sh starts");
            let frist = Instant::now() + Duration::from_secs(15);
            let mut kind_ende = None;
            while !kind.ist_zu_ende() {
                assert!(
                    Instant::now() < frist,
                    "halten {halten}: Kindende did not come"
                );
                kind.lies(Duration::from_millis(20));
                if kind_ende.is_none() && matches!(kind.prozess.try_wait(), Ok(Some(_))) {
                    kind_ende = Some(Instant::now());
                }
            }
            let nach = kind_ende.map_or(Duration::ZERO, |t| t.elapsed());
            assert!(
                nach <= Duration::from_secs(5),
                "halten {halten}: Kindende came {nach:?} after the end of the child"
            );
            assert!(
                kind.slave.is_none(),
                "halten {halten}: the carrier still holds the slave"
            );
        }
    }
}
