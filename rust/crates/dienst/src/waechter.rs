//! macOS: the watch of the runs (contract `macos-einschluss`, "Prozessende: Wächteramt des Dienstes" and the Nachtrag "Bau des
//! Wächters"; Fassung 2, section 4.1; contract `dienst/macos`, "Merkmal-Ordner, festgeschrieben"). Under macOS there is neither a
//! PID namespace nor a job object; the service itself ends every process of a run.
//!
//! The mark of a run: the folder `merkmal/<sitzung>/` below the socket folder (mode 0700) with the two empty files `kennung` and
//! `gegen` (mode 0400). The profile of the run allows `file-write-data` on `kennung` and does not name `gegen`. A process belongs to
//! the run exactly when its profile allows `file-write-data` on `kennung` and denies it on `gegen` (`sandbox_check`). A process cannot
//! put off its profile (contract, D17, D18), so `setpgid`, `setsid` and a double `fork` keep the mark; a process without a profile is
//! allowed both, a profile without the line neither.
//!
//! SECURITY: the watch signals only a process of the own user that carries the mark of the run, never by name, pattern or process
//! group. Right before each signal it asks again: the mark, and the same start time as when it was found (a pid taken by another
//! process after the end of the found one has another start time and gets no signal). The folder of a run is removed only when no
//! process with its mark is found any more, and only through the descriptor of `merkmal` after a comparison of device and inode.
//!
//! The order: SIGTERM to every process with the mark (also to one that appears during the deadline), up to [`FRIST`] for all of them
//! to end, then SIGKILL in rounds until none is found. At the start of the service, before any session, the same order runs for every
//! folder below `merkmal/` (a service that died hard left them, M16).

use std::collections::BTreeSet;
use std::ffi::CString;
use std::io::Write as _;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rustix::fs::{AtFlags, Dir, Mode, OFlags, fchmod, fstat, getpath, mkdirat, openat, statat};
use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process};

use crate::fehler::StartFehler;
use crate::loeschen::ORDNER_OFFEN;
use crate::sys::Prozessblick;

/// The fixed deadline between SIGTERM and SIGKILL (contract `macos-einschluss`, "Ablauf": 5 s).
pub(crate) const FRIST: Duration = Duration::from_secs(5);
/// The folder of the marks below the socket folder.
pub(crate) const ORDNER: &str = "merkmal";
/// The file the profile of a run allows to write.
pub(crate) const KENNUNG: &str = "kennung";
/// The file no profile names.
pub(crate) const GEGEN: &str = "gegen";
/// The pause between two searches.
const TAKT: Duration = Duration::from_millis(20);
/// The rounds of SIGKILL after the deadline; a process that is still found after them stays, and so does the folder of its mark.
const KILL_RUNDEN: usize = 100;
/// The mode of the folders.
const ORDNER_MODUS: u32 = 0o700;

/// The mark of one run: the resolved paths of its two files and the folder that holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Merkmal {
    /// The name of the folder below `merkmal/` (the identifier of the session).
    pub(crate) name: String,
    /// The resolved path of `kennung`.
    pub(crate) kennung: CString,
    /// The resolved path of `gegen`.
    pub(crate) gegen: CString,
    /// Device and inode of the folder, for its removal.
    geraet: i64,
    inode: u64,
}

/// What the watch needs of the system. [`System`] is the real one; the tests have a fake.
pub(crate) trait Blick {
    /// Every live process of the own user, without the own process.
    fn prozesse(&self) -> Vec<Prozessblick>;
    /// The process `pid` now; `None` when there is none.
    fn prozess(&self, pid: u32) -> Option<Prozessblick>;
    /// `true` when the profile of `pid` allows `file-write-data` on `kennung` of `m` and denies it on `gegen`.
    fn traegt(&self, pid: u32, m: &Merkmal) -> bool;
    /// Sends `signal` to `pid`.
    fn signal(&self, pid: u32, signal: Signal);
    /// Waits `dauer`.
    fn warten(&self, dauer: Duration);
    /// The time now.
    fn jetzt(&self) -> Instant;
}

/// The system of this machine.
pub(crate) struct System;

impl Blick for System {
    fn prozesse(&self) -> Vec<Prozessblick> {
        let (ich, uid) = (std::process::id(), crate::sys::euid());
        crate::sys::alle_pids()
            .into_iter()
            .filter(|&p| p != ich)
            .filter_map(crate::sys::prozess)
            .filter(|p| p.uid == uid && !p.beendet)
            .collect()
    }

    fn prozess(&self, pid: u32) -> Option<Prozessblick> {
        crate::sys::prozess(pid)
    }

    fn traegt(&self, pid: u32, m: &Merkmal) -> bool {
        crate::sys::schreiben_erlaubt(pid, &m.kennung) == Some(true)
            && crate::sys::schreiben_erlaubt(pid, &m.gegen) == Some(false)
    }

    fn signal(&self, pid: u32, signal: Signal) {
        if let Some(p) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
            let _ = kill_process(p, signal);
        }
    }

    fn warten(&self, dauer: Duration) {
        std::thread::sleep(dauer);
    }

    fn jetzt(&self) -> Instant {
        Instant::now()
    }
}

/// What one end did: the processes found with a mark, the SIGTERM and SIGKILL sent, and the processes still found at the end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bilanz {
    pub(crate) gefunden: usize,
    pub(crate) term: usize,
    pub(crate) kill: usize,
    pub(crate) rest: usize,
}

/// `true` when `pid` carries one of the marks `ms`.
fn traegt_eines(b: &impl Blick, ms: &[Merkmal], pid: u32) -> bool {
    ms.iter().any(|m| b.traegt(pid, m))
}

/// The live processes of the own user with one of the marks `ms`.
fn treffer(b: &impl Blick, ms: &[Merkmal]) -> Vec<Prozessblick> {
    b.prozesse()
        .into_iter()
        .filter(|p| traegt_eines(b, ms, p.pid))
        .collect()
}

/// Sends `signal` to the found process `p` when it still carries a mark and is still the same process (same start, same user, not
/// ended). `true` when the signal went out.
fn senden(b: &impl Blick, ms: &[Merkmal], p: &Prozessblick, signal: Signal) -> bool {
    // SECURITY: the mark first, then the identity of the process, right before the signal
    if !traegt_eines(b, ms, p.pid) {
        return false;
    }
    match b.prozess(p.pid) {
        Some(jetzt) if jetzt.start == p.start && jetzt.uid == p.uid && !jetzt.beendet => {
            b.signal(p.pid, signal);
            true
        }
        _ => false,
    }
}

/// Ends every process with one of the marks `ms`: SIGTERM, up to [`FRIST`], then SIGKILL in rounds (see the module).
pub(crate) fn beenden(b: &impl Blick, ms: &[Merkmal]) -> Bilanz {
    let mut bilanz = Bilanz::default();
    if ms.is_empty() {
        return bilanz;
    }
    let mut gesehen: BTreeSet<(u32, u64)> = BTreeSet::new();
    let ende = b.jetzt() + FRIST;
    loop {
        let t = treffer(b, ms);
        if t.is_empty() {
            return bilanz;
        }
        for p in &t {
            if gesehen.insert((p.pid, p.start)) {
                bilanz.gefunden += 1;
                if senden(b, ms, p, Signal::TERM) {
                    bilanz.term += 1;
                }
            }
        }
        if b.jetzt() >= ende {
            break;
        }
        b.warten(TAKT);
    }
    for _ in 0..KILL_RUNDEN {
        let t = treffer(b, ms);
        if t.is_empty() {
            return bilanz;
        }
        for p in &t {
            if gesehen.insert((p.pid, p.start)) {
                bilanz.gefunden += 1;
            }
            if senden(b, ms, p, Signal::KILL) {
                bilanz.kill += 1;
            }
        }
        b.warten(TAKT);
    }
    bilanz.rest = treffer(b, ms).len();
    bilanz
}

/// An error of the folder of the marks as `std::io::Error`.
fn io(e: Errno) -> std::io::Error {
    std::io::Error::from(e)
}

/// Opens the folder `merkmal` below the socket folder `wurzel`, never through a link; with `anlegen` it is made when it is missing.
/// `Ok(None)`: it is missing and was not to be made. Error: it is no folder, not of the own user or not mode 0700.
fn merkmale_oeffnen(wurzel: BorrowedFd<'_>, anlegen: bool) -> std::io::Result<Option<OwnedFd>> {
    let neu = match statat(wurzel, ORDNER, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => false,
        Err(Errno::NOENT) if anlegen => {
            mkdirat(wurzel, ORDNER, Mode::RWXU).map_err(io)?;
            true
        }
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    let fd = openat(wurzel, ORDNER, ORDNER_OFFEN, Mode::empty()).map_err(io)?;
    if neu {
        // the umask may have taken bits of the mode
        fchmod(&fd, Mode::RWXU).map_err(io)?;
    }
    ordner_pruefen(&fd)?;
    Ok(Some(fd))
}

/// A folder of the watch: of the own user with mode 0700.
fn ordner_pruefen(fd: &OwnedFd) -> std::io::Result<()> {
    let st = fstat(fd).map_err(io)?;
    if st.st_uid != crate::sys::euid() || u32::from(st.st_mode) & 0o7777 != ORDNER_MODUS {
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    Ok(())
}

/// The mark of the folder `name` below the open folder `merkmale`: its resolved path (`F_GETPATH`), device and inode.
fn merkmal_von(merkmale: BorrowedFd<'_>, name: &str) -> std::io::Result<Merkmal> {
    let d = openat(merkmale, name, ORDNER_OFFEN, Mode::empty()).map_err(io)?;
    let st = fstat(&d).map_err(io)?;
    let pfad = getpath(&d)
        .map_err(io)?
        .into_string()
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
    let datei = |n: &str| {
        CString::new(format!("{pfad}/{n}"))
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))
    };
    Ok(Merkmal {
        name: name.to_owned(),
        kennung: datei(KENNUNG)?,
        gegen: datei(GEGEN)?,
        geraet: i64::from(st.st_dev),
        inode: st.st_ino,
    })
}

/// Removes the folder of `m` below `merkmal`, only when the entry is still the folder of `m` (device and inode). `true` when removed.
fn entfernen(wurzel: BorrowedFd<'_>, m: &Merkmal) -> bool {
    let Ok(Some(merkmale)) = merkmale_oeffnen(wurzel, false) else {
        return false;
    };
    match statat(&merkmale, m.name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
        Ok(st) if i64::from(st.st_dev) == m.geraet && st.st_ino == m.inode => {
            crate::loeschen::ordner_entfernen(merkmale.as_fd(), &m.name)
        }
        _ => false,
    }
}

/// One line on stderr when processes with a mark survived the end (the folder of their mark stays).
fn rest_melden(name: &str, b: Bilanz) {
    if b.rest > 0 {
        let _ = writeln!(
            std::io::stderr(),
            "wb-dienst: waechter: {name}: {} Prozesse mit Merkmal nach SIGKILL",
            b.rest
        );
    }
}

/// Ends the processes with the marks `ms` and removes their folders when none is left.
/// Held while a mark is made and while the empty folder `merkmal` is removed, so that no mark is made in a folder that is being removed.
static SPERRE: Mutex<()> = Mutex::new(());

/// Removes the folder `merkmal` when it is empty (the socket folder holds it only while a run has a mark, so that the listing of the
/// folder in the cases of contract `dienst` stays as it was). A folder with a mark in it stays.
fn leer_entfernen(wurzel: BorrowedFd<'_>) {
    let _sperre = SPERRE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = rustix::fs::unlinkat(wurzel, ORDNER, AtFlags::REMOVEDIR);
}

/// A start refused after its mark was made (the child did not start, or it was ended at once): the processes with the mark end (none,
/// as a rule) and the folder of the mark goes, then the folder `merkmal` when it is empty.
pub(crate) fn verwerfen(wurzel: BorrowedFd<'_>, sitzung: &str) {
    if let Ok(Some(merkmale)) = merkmale_oeffnen(wurzel, false)
        && let Ok(m) = merkmal_von(merkmale.as_fd(), sitzung)
    {
        beenden_und_entfernen(&System, wurzel, std::slice::from_ref(&m));
    }
    leer_entfernen(wurzel);
}

fn beenden_und_entfernen(b: &impl Blick, wurzel: BorrowedFd<'_>, ms: &[Merkmal]) -> Bilanz {
    let bilanz = beenden(b, ms);
    if bilanz.rest == 0 {
        for m in ms {
            entfernen(wurzel, m);
        }
    } else {
        for m in ms {
            rest_melden(&m.name, bilanz);
        }
    }
    bilanz
}

/// Makes the mark of the session `sitzung` before "Lauf starten" starts (contract `dienst/macos`, table "Merkmal-Ordner"): the folder
/// `merkmal/<sitzung>` exclusively with mode 0700, the files `kennung` and `gegen` with `O_CREAT | O_EXCL | O_NOFOLLOW` and mode 0400.
/// A folder of the same name left by a start that failed before its child is ended and removed first (identifiers are handed out
/// once per run of the service, so no live session has it).
///
/// # Errors
/// Any error of the system; the caller refuses the start.
pub(crate) fn anlegen(wurzel: BorrowedFd<'_>, sitzung: &str) -> std::io::Result<Merkmal> {
    let m = anlegen_mit(&System, wurzel, sitzung)?;
    // fail closed: the service itself (without a profile of a run) must be allowed both files. A policy around the service that
    // denies `kennung` (the platform, or Seatbelt around the service) would deny it to every run too, and the watch would find nobody.
    let ich = std::process::id();
    if crate::sys::schreiben_erlaubt(ich, &m.kennung) != Some(true)
        || crate::sys::schreiben_erlaubt(ich, &m.gegen) != Some(true)
    {
        entfernen(wurzel, &m);
        return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    }
    Ok(m)
}

fn anlegen_mit(b: &impl Blick, wurzel: BorrowedFd<'_>, sitzung: &str) -> std::io::Result<Merkmal> {
    if !crate::loeschen::name_gut(sitzung) {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidInput));
    }
    let _sperre = SPERRE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let merkmale = merkmale_oeffnen(wurzel, true)?
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
    if statat(&merkmale, sitzung, AtFlags::SYMLINK_NOFOLLOW).is_ok() {
        // a folder whose processes live on stays, and `mkdirat` below refuses the start; a link or file is removed itself
        match merkmal_von(merkmale.as_fd(), sitzung) {
            Ok(m) => {
                beenden_und_entfernen(b, wurzel, std::slice::from_ref(&m));
            }
            Err(_) => {
                crate::loeschen::ordner_entfernen(merkmale.as_fd(), sitzung);
            }
        }
    }
    mkdirat(&merkmale, sitzung, Mode::RWXU).map_err(io)?;
    let d = openat(&merkmale, sitzung, ORDNER_OFFEN, Mode::empty()).map_err(io)?;
    fchmod(&d, Mode::RWXU).map_err(io)?;
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    for name in [KENNUNG, GEGEN] {
        let f = openat(&d, name, flags, Mode::RUSR).map_err(io)?;
        fchmod(&f, Mode::RUSR).map_err(io)?;
    }
    merkmal_von(merkmale.as_fd(), sitzung)
}

/// The threads of the ends of sessions; the end of the service waits for them ([`abwarten`]).
static FAEDEN: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// The end of the session whose folder is `ordner` (`<socket folder>/s-<n>`): in a thread of its own (the loop of the service goes on
/// during the deadline), the processes with its mark end and its folder below `merkmal/` goes. Without a folder of a mark nothing.
pub(crate) fn ende_anstossen(wurzel: &Arc<crate::sys::Ordner>, ordner: &Path) {
    let Some(name) = ordner.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let Ok(Some(merkmale)) = merkmale_oeffnen(wurzel.as_fd(), false) else {
        return;
    };
    let Ok(m) = merkmal_von(merkmale.as_fd(), name) else {
        return;
    };
    let w = Arc::clone(wurzel);
    let faden = std::thread::spawn(move || {
        beenden_und_entfernen(&System, w.as_fd(), std::slice::from_ref(&m));
        leer_entfernen(w.as_fd());
    });
    if let Ok(mut f) = FAEDEN.lock() {
        f.retain(|h| !h.is_finished());
        f.push(faden);
    }
}

/// The end of the service: waits for every thread of [`ende_anstossen`], then removes the folder `merkmal` when it is empty (the socket
/// folder is left as it was found, contract `dienst`, the cases `di12_*` with `ordner_inhalt`). A folder that still holds the mark of a
/// run whose processes did not end stays for the next start.
pub(crate) fn abwarten(wurzel: BorrowedFd<'_>) {
    let faeden = FAEDEN
        .lock()
        .map(|mut f| std::mem::take(&mut *f))
        .unwrap_or_default();
    for f in faeden {
        let _ = f.join();
    }
    leer_entfernen(wurzel);
}

/// The start of the service (M16): every folder below `merkmal` is the mark of a run of an earlier service. Its processes end and the
/// folders go, before any session starts; then `merkmal` goes when it is empty. Without `merkmal` nothing happens (the first mark makes
/// it, [`anlegen`]).
///
/// # Errors
/// Exit code 1 when the folder `merkmal` cannot be opened or listed, or has the wrong owner or mode (no run without a watch).
pub(crate) fn beim_start(wurzel: BorrowedFd<'_>) -> Result<Bilanz, StartFehler> {
    beim_start_mit(&System, wurzel)
}

fn beim_start_mit(b: &impl Blick, wurzel: BorrowedFd<'_>) -> Result<Bilanz, StartFehler> {
    let fehler = |_| StartFehler::neu(1, "Ordner der Merkmale unbrauchbar");
    let Some(merkmale) = merkmale_oeffnen(wurzel, false).map_err(fehler)? else {
        return Ok(Bilanz::default());
    };
    let liste = Dir::read_from(&merkmale).map_err(|e| fehler(io(e)))?;
    let mut ms = Vec::new();
    for eintrag in liste.flatten() {
        let Ok(name) = eintrag.file_name().to_str() else {
            continue;
        };
        if !crate::loeschen::name_gut(name) {
            continue;
        }
        match merkmal_von(merkmale.as_fd(), name) {
            Ok(m) => ms.push(m),
            // no folder (a file or a link): no profile can name it, it is removed
            Err(_) => {
                crate::loeschen::ordner_entfernen(merkmale.as_fd(), name);
            }
        }
    }
    let bilanz = beenden_und_entfernen(b, wurzel, &ms);
    drop(merkmale);
    leer_entfernen(wurzel);
    Ok(bilanz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    /// A process of the fake system.
    #[derive(Clone)]
    struct Fp {
        start: u64,
        uid: u32,
        /// The index of the mark it carries.
        merkmal: Option<usize>,
        /// Ends on SIGTERM.
        endet_bei_term: bool,
        /// Forks one child with the same mark at its first SIGTERM (pid, start).
        kind_bei_term: Option<(u32, u64)>,
    }

    /// The fake system: a table of processes, a clock that `warten` moves, and the signals it saw.
    struct Fake {
        prozesse: RefCell<BTreeMap<u32, Fp>>,
        ms: Vec<Merkmal>,
        uhr: Cell<Instant>,
        signale: RefCell<Vec<(u32, Signal)>>,
        /// Before the signal to this pid goes out, the process is replaced by another one with the same pid (pid reuse).
        tausch: RefCell<Option<(u32, Fp)>>,
    }

    impl Fake {
        fn neu(ms: Vec<Merkmal>, p: &[(u32, Fp)]) -> Self {
            Self {
                prozesse: RefCell::new(p.iter().cloned().collect()),
                ms,
                uhr: Cell::new(Instant::now()),
                signale: RefCell::new(Vec::new()),
                tausch: RefCell::new(None),
            }
        }

        fn signale(&self, sig: Signal) -> Vec<u32> {
            self.signale
                .borrow()
                .iter()
                .filter(|s| s.1 == sig)
                .map(|s| s.0)
                .collect()
        }

        fn lebt(&self, pid: u32) -> bool {
            self.prozesse.borrow().contains_key(&pid)
        }
    }

    impl Blick for Fake {
        fn prozesse(&self) -> Vec<Prozessblick> {
            self.prozesse
                .borrow()
                .iter()
                .filter(|(_, p)| p.uid == 501)
                .map(|(&pid, p)| Prozessblick {
                    pid,
                    uid: p.uid,
                    start: p.start,
                    beendet: false,
                })
                .collect()
        }

        fn prozess(&self, pid: u32) -> Option<Prozessblick> {
            // the reuse happens between the search and the signal
            if let Some((t, neu)) = self.tausch.borrow_mut().take_if(|(t, _)| *t == pid) {
                self.prozesse.borrow_mut().insert(t, neu);
            }
            self.prozesse.borrow().get(&pid).map(|p| Prozessblick {
                pid,
                uid: p.uid,
                start: p.start,
                beendet: false,
            })
        }

        fn traegt(&self, pid: u32, m: &Merkmal) -> bool {
            let i = self.ms.iter().position(|x| x == m);
            self.prozesse
                .borrow()
                .get(&pid)
                .is_some_and(|p| p.merkmal.is_some() && p.merkmal == i)
        }

        fn signal(&self, pid: u32, signal: Signal) {
            self.signale.borrow_mut().push((pid, signal));
            let mut t = self.prozesse.borrow_mut();
            let Some(p) = t.get(&pid).cloned() else {
                return;
            };
            if signal == Signal::KILL || p.endet_bei_term {
                t.remove(&pid);
            }
            if signal == Signal::TERM
                && let Some((kpid, kstart)) = p.kind_bei_term
            {
                t.insert(
                    kpid,
                    Fp {
                        start: kstart,
                        kind_bei_term: None,
                        ..p
                    },
                );
            }
        }

        fn warten(&self, dauer: Duration) {
            self.uhr.set(self.uhr.get() + dauer);
        }

        fn jetzt(&self) -> Instant {
            self.uhr.get()
        }
    }

    fn m(name: &str) -> Merkmal {
        Merkmal {
            name: name.to_owned(),
            kennung: CString::new(format!("/x/{name}/kennung")).expect("path"),
            gegen: CString::new(format!("/x/{name}/gegen")).expect("path"),
            geraet: 1,
            inode: name.len() as u64,
        }
    }

    fn fp(start: u64, merkmal: Option<usize>, endet_bei_term: bool) -> Fp {
        Fp {
            start,
            uid: 501,
            merkmal,
            endet_bei_term,
            kind_bei_term: None,
        }
    }

    /// Processes with the mark end on SIGTERM; a twin without the mark, one with the mark of another run and one of another user get
    /// no signal.
    #[test]
    fn nur_prozesse_mit_dem_merkmal() {
        let mut fremd = fp(5, Some(0), true);
        fremd.uid = 0;
        let f = Fake::neu(
            vec![m("s-1"), m("s-2")],
            &[
                (10, fp(1, Some(0), true)),
                (11, fp(1, None, true)),
                (12, fp(2, Some(1), true)),
                (13, fremd),
            ],
        );
        let b = beenden(&f, std::slice::from_ref(&f.ms[0]));
        assert_eq!(
            b,
            Bilanz {
                gefunden: 1,
                term: 1,
                kill: 0,
                rest: 0
            }
        );
        assert_eq!(f.signale(Signal::TERM), vec![10]);
        assert_eq!(f.signale(Signal::KILL), Vec::<u32>::new());
        assert!(f.lebt(11) && f.lebt(12) && f.lebt(13));
    }

    /// A process that ignores SIGTERM gets SIGKILL only after the whole deadline.
    #[test]
    fn sigkill_erst_nach_der_frist() {
        let f = Fake::neu(vec![m("s-1")], &[(20, fp(7, Some(0), false))]);
        let anfang = f.jetzt();
        let b = beenden(&f, &f.ms.clone());
        assert_eq!(b.term, 1);
        assert_eq!(b.kill, 1);
        assert_eq!(b.rest, 0);
        assert!(!f.lebt(20));
        assert!(f.jetzt() - anfang >= FRIST);
        assert!(f.jetzt() - anfang < FRIST + TAKT * 2);
        assert_eq!(
            f.signale.borrow().as_slice(),
            &[(20, Signal::TERM), (20, Signal::KILL)]
        );
    }

    /// A child forked during the deadline carries the mark too and gets SIGTERM of its own.
    #[test]
    fn neues_kind_waehrend_der_frist() {
        let mut p = fp(1, Some(0), true);
        p.kind_bei_term = Some((31, 2));
        let f = Fake::neu(vec![m("s-1")], &[(30, p)]);
        let b = beenden(&f, &f.ms.clone());
        assert_eq!(b.gefunden, 2);
        assert_eq!(f.signale(Signal::TERM), vec![30, 31]);
        assert_eq!(b.rest, 0);
    }

    /// A pid taken by another process between the search and the signal (another start time, no mark) gets no signal; one that
    /// kept the pid with another start time but the mark gets none either, it is found again in the next search.
    #[test]
    fn wiederverwendete_pid_bekommt_kein_signal() {
        let f = Fake::neu(vec![m("s-1")], &[(40, fp(1, Some(0), true))]);
        *f.tausch.borrow_mut() = Some((40, fp(99, None, true)));
        let b = beenden(&f, &f.ms.clone());
        assert_eq!(f.signale.borrow().len(), 0);
        assert!(f.lebt(40));
        assert_eq!(b.term, 0);
        assert_eq!(b.rest, 0);
        let f = Fake::neu(vec![m("s-1")], &[(41, fp(1, Some(0), true))]);
        *f.tausch.borrow_mut() = Some((41, fp(98, Some(0), true)));
        let b = beenden(&f, &f.ms.clone());
        // the new process with the mark is found in the next search and ends there
        assert_eq!(f.signale(Signal::TERM), vec![41]);
        assert_eq!(b.gefunden, 2);
        assert!(!f.lebt(41));
    }

    /// Without marks nothing is searched or signalled; with several marks every one counts.
    #[test]
    fn leer_und_mehrere_merkmale() {
        let f = Fake::neu(
            vec![m("s-1"), m("s-2")],
            &[(50, fp(1, Some(0), true)), (51, fp(1, Some(1), true))],
        );
        assert_eq!(beenden(&f, &[]), Bilanz::default());
        assert_eq!(f.signale.borrow().len(), 0);
        let b = beenden(&f, &f.ms.clone());
        assert_eq!(b.term, 2);
        assert!(!f.lebt(50) && !f.lebt(51));
    }

    /// A throw-away socket folder of mode 0700.
    fn wurzel(name: &str) -> (std::path::PathBuf, OwnedFd) {
        use std::os::unix::fs::PermissionsExt;
        let p = std::fs::canonicalize(std::env::temp_dir())
            .expect("tmp")
            .join(format!("waechter-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir(&p).expect("folder");
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).expect("mode");
        let fd = openat(rustix::fs::CWD, &p, ORDNER_OFFEN, Mode::empty()).expect("open");
        (p, fd)
    }

    fn modus(p: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::symlink_metadata(p)
            .expect("entry")
            .permissions()
            .mode()
            & 0o7777
    }

    /// The mark: folders 0700, files 0400 and empty, resolved paths; a second start of the same name ends the old one first; the end
    /// removes the folder only while it is the same folder.
    #[test]
    fn anlegen_und_entfernen() {
        let (p, fd) = wurzel("anlegen");
        let f = Fake::neu(vec![], &[]);
        let mk = anlegen_mit(&f, fd.as_fd(), "s-1").expect("mark");
        assert_eq!(modus(&p.join(ORDNER)), 0o700);
        assert_eq!(modus(&p.join("merkmal/s-1")), 0o700);
        for n in [KENNUNG, GEGEN] {
            let d = p.join("merkmal/s-1").join(n);
            assert_eq!(modus(&d), 0o400);
            assert_eq!(std::fs::metadata(&d).expect("file").len(), 0);
        }
        let echt = std::fs::canonicalize(p.join("merkmal/s-1/kennung")).expect("real");
        assert_eq!(
            mk.kennung.to_str().expect("utf-8"),
            echt.to_str().expect("utf-8")
        );
        assert!(
            mk.gegen
                .to_str()
                .expect("utf-8")
                .ends_with("/merkmal/s-1/gegen")
        );
        // the same name again: the old folder is a leftover, ended and replaced
        let mk2 = anlegen_mit(&f, fd.as_fd(), "s-1").expect("mark again");
        assert_ne!(mk.inode, mk2.inode);
        // the old mark no longer names the folder: nothing is removed
        assert!(!entfernen(fd.as_fd(), &mk));
        assert!(p.join("merkmal/s-1").exists());
        assert!(entfernen(fd.as_fd(), &mk2));
        assert!(!p.join("merkmal/s-1").exists());
        assert!(anlegen_mit(&f, fd.as_fd(), "../x").is_err());
        assert!(anlegen_mit(&f, fd.as_fd(), "").is_err());
        let _ = std::fs::remove_dir_all(&p);
    }

    /// The real system: the own process may write both files of a fresh mark, so `anlegen` keeps it; no process carries it yet.
    #[test]
    fn anlegen_mit_dem_system() {
        let (p, fd) = wurzel("system");
        let mk = anlegen(fd.as_fd(), "s-9").expect("mark");
        assert!(p.join("merkmal/s-9/kennung").exists());
        assert!(!System.traegt(std::process::id(), &mk));
        assert_eq!(treffer(&System, std::slice::from_ref(&mk)), Vec::new());
        assert!(entfernen(fd.as_fd(), &mk));
        let _ = std::fs::remove_dir_all(&p);
    }

    /// A view in which no signal ends a process (like one the system cannot end).
    struct Zaeh<'a>(&'a Fake);

    impl Blick for Zaeh<'_> {
        fn prozesse(&self) -> Vec<Prozessblick> {
            self.0.prozesse()
        }
        fn prozess(&self, pid: u32) -> Option<Prozessblick> {
            self.0.prozess(pid)
        }
        fn traegt(&self, pid: u32, m: &Merkmal) -> bool {
            self.0.traegt(pid, m)
        }
        fn signal(&self, pid: u32, signal: Signal) {
            self.0.signale.borrow_mut().push((pid, signal));
        }
        fn warten(&self, dauer: Duration) {
            self.0.warten(dauer);
        }
        fn jetzt(&self) -> Instant {
            self.0.jetzt()
        }
    }

    /// A leftover whose process does not end stays, and the start of the same name is refused.
    #[test]
    fn rest_bleibt_und_start_wird_abgelehnt() {
        let (p, fd) = wurzel("rest");
        let f = Fake::neu(vec![], &[]);
        let mk = anlegen_mit(&f, fd.as_fd(), "s-3").expect("mark");
        let f = Fake::neu(vec![mk.clone()], &[(60, fp(1, Some(0), false))]);
        let z = Zaeh(&f);
        assert!(anlegen_mit(&z, fd.as_fd(), "s-3").is_err());
        assert!(p.join("merkmal/s-3/kennung").exists());
        assert_eq!(f.signale(Signal::KILL).len(), KILL_RUNDEN);
        let b = beim_start_mit(&z, fd.as_fd()).expect("start");
        assert_eq!(b.rest, 1);
        assert!(p.join("merkmal/s-3").exists());
        // the folder with a mark stays at the end of the service too
        abwarten(fd.as_fd());
        assert!(p.join("merkmal/s-3").exists());
        let _ = std::fs::remove_dir_all(&p);
    }

    /// The start: without the folder nothing is made; every leftover folder is ended and removed, a file in its place too, and then the
    /// empty folder `merkmal`; a folder of the wrong mode stops the start and every new mark.
    #[test]
    fn beim_start_raeumt_auf() {
        use std::os::unix::fs::PermissionsExt;
        let (p, fd) = wurzel("start");
        let f = Fake::neu(vec![], &[]);
        assert_eq!(
            beim_start_mit(&f, fd.as_fd()).expect("start"),
            Bilanz::default()
        );
        assert!(!p.join(ORDNER).exists());
        let a = anlegen_mit(&f, fd.as_fd(), "s-1").expect("mark");
        let b = anlegen_mit(&f, fd.as_fd(), "s-2").expect("mark");
        std::fs::write(p.join("merkmal/datei"), "").expect("file");
        let f = Fake::neu(
            vec![a, b],
            &[
                (70, fp(1, Some(0), true)),
                (71, fp(1, Some(1), false)),
                (72, fp(1, None, true)),
            ],
        );
        let bilanz = beim_start_mit(&f, fd.as_fd()).expect("start");
        assert_eq!(bilanz.gefunden, 2);
        assert_eq!(bilanz.rest, 0);
        assert!(!f.lebt(70) && !f.lebt(71) && f.lebt(72));
        assert!(!p.join(ORDNER).exists(), "the empty folder goes");
        std::fs::create_dir(p.join(ORDNER)).expect("folder");
        std::fs::set_permissions(p.join(ORDNER), std::fs::Permissions::from_mode(0o755))
            .expect("mode");
        assert!(beim_start_mit(&f, fd.as_fd()).is_err());
        assert!(anlegen_mit(&f, fd.as_fd(), "s-4").is_err());
        // a mark refused after it was made: its folder goes, and the empty `merkmal` with it
        std::fs::set_permissions(p.join(ORDNER), std::fs::Permissions::from_mode(0o700))
            .expect("mode");
        anlegen_mit(&f, fd.as_fd(), "s-5").expect("mark");
        verwerfen(fd.as_fd(), "s-5");
        assert!(!p.join(ORDNER).exists());
        let _ = std::fs::remove_dir_all(&p);
    }
}
