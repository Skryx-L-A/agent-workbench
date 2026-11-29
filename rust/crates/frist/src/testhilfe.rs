//! Test help for reproductions of `EINTR` (feature `testhilfe`, for tests only): a bounded source of children and the lock
//! that runs every test with children of one test program one after the other.
//!
//! A [`Kinderquelle`] starts at most [`HOECHSTENS`] threads. Each thread starts `/usr/bin/true` at most `je` times, one
//! child after the other, and waits for each child before the next (`Command::status`), so the source never has more
//! than [`HOECHSTENS`] children at the same time and leaves none behind. The source holds the lock ([`sperre`]) from its
//! start to its end; a second source of the same test program waits until the first has ended. Its end
//! ([`Kinderquelle::beenden`], or the drop when a test panics) stops the threads and waits for them and their children.
//!
//! [`anhalten_und_fortsetzen`] stops the own process once and lets it go on, with one child: the deterministic way to
//! give every blocked reader with a time limit an `EINTR` (Linux).
//!
//! A crate takes it as a dev-dependency: `frist = { path = "../frist", features = ["testhilfe"] }`. The feature is off in
//! every delivered build, so the adapter itself stays without a thread.

use std::io;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

/// Most children of a source at the same time (and most threads of a source).
pub const HOECHSTENS: usize = 4;

/// The program each child runs; it exists under Linux and macOS.
pub const PROGRAMM: &str = "/usr/bin/true";

/// The lock of all tests with children in one test program.
static SPERRE: Mutex<()> = Mutex::new(());
/// Children of all sources of this test program that run now, and the most that ran at the same time.
static AKTIV: AtomicUsize = AtomicUsize::new(0);
static SPITZE: AtomicUsize = AtomicUsize::new(0);
/// Threads of all sources of this test program that have not ended.
static LAUFEND: AtomicUsize = AtomicUsize::new(0);

/// The most children of the sources of this test program that ran at the same time so far (counted around each child).
#[must_use]
pub fn spitze() -> usize {
    SPITZE.load(Ordering::SeqCst)
}

/// The threads of all sources of this test program that have not ended; 0 after every end of a source.
#[must_use]
pub fn laufend() -> usize {
    LAUFEND.load(Ordering::SeqCst)
}

/// Takes the lock of all tests with children of this test program; it waits while another test holds it. A test that
/// panicked while it held the lock does not block the next one.
pub fn sperre() -> MutexGuard<'static, ()> {
    SPERRE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shell that stops this process and lets it go on: `SIGSTOP`, 50 ms, `SIGCONT`.
const ANHALTEN: &str = r#"kill -STOP "$1"; sleep 0.05; kill -CONT "$1""#;

/// Stops this process for about 50 ms and lets it go on (`SIGSTOP`, then `SIGCONT`), through one child `/bin/sh` that
/// this call waits for (and its own child `sleep`). Under Linux every read and write that blocks on a socket with a time
/// limit then ends with `EINTR`, in every thread of the process, also without a handler (signal(7)); a call without a time
/// limit is restarted. This is the deterministic counter probe for a reader: it sees `EINTR` with no source of children.
/// The caller holds the lock ([`sperre`]), so no other test of the program runs children meanwhile; this call has one child
/// at a time and is not counted in [`spitze`].
///
/// # Errors
///
/// The child could not start, or it did not end with 0.
pub fn anhalten_und_fortsetzen(_sperre: &MutexGuard<'static, ()>) -> io::Result<()> {
    let pid = std::process::id().to_string();
    let s = Command::new("/bin/sh")
        .args(["-c", ANHALTEN, "sh", &pid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if s.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "the stop and go on ended with {s}"
        )))
    }
}

/// A bounded source of children (see the module documentation).
pub struct Kinderquelle {
    halt: Arc<AtomicBool>,
    gestartet: Arc<AtomicU64>,
    faeden: Vec<JoinHandle<()>>,
    _sperre: MutexGuard<'static, ()>,
}

impl Kinderquelle {
    /// Takes the lock ([`sperre`]) and starts `faeden` threads, at most [`HOECHSTENS`]; each starts at most `je` children,
    /// one after the other.
    #[must_use = "a source that is dropped stops at once"]
    pub fn starten(faeden: usize, je: u64) -> Kinderquelle {
        let gesperrt = sperre();
        let halt = Arc::new(AtomicBool::new(false));
        let gestartet = Arc::new(AtomicU64::new(0));
        let faeden = (0..faeden.min(HOECHSTENS))
            .map(|_| {
                let (halt, gestartet) = (Arc::clone(&halt), Arc::clone(&gestartet));
                LAUFEND.fetch_add(1, Ordering::SeqCst);
                thread::spawn(move || {
                    for _ in 0..je {
                        if halt.load(Ordering::Relaxed) {
                            break;
                        }
                        let jetzt = AKTIV.fetch_add(1, Ordering::SeqCst) + 1;
                        SPITZE.fetch_max(jetzt, Ordering::SeqCst);
                        let s = Command::new(PROGRAMM)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                        AKTIV.fetch_sub(1, Ordering::SeqCst);
                        if s.is_ok() {
                            gestartet.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    LAUFEND.fetch_sub(1, Ordering::SeqCst);
                })
            })
            .collect();
        Kinderquelle {
            halt,
            gestartet,
            faeden,
            _sperre: gesperrt,
        }
    }

    /// The number of threads of the source.
    #[must_use]
    pub fn faeden(&self) -> usize {
        self.faeden.len()
    }

    /// The children that ran so far.
    #[must_use]
    pub fn gestartet(&self) -> u64 {
        self.gestartet.load(Ordering::Relaxed)
    }

    /// Stops the threads, waits for them and their children, and returns the number of children that ran.
    #[must_use = "the number of children is the proof of the run; drop the source to end it without the number"]
    pub fn beenden(mut self) -> u64 {
        self.anhalten();
        self.gestartet()
    }

    fn anhalten(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
        for f in self.faeden.drain(..) {
            // a thread that panicked has no child left; its panic is not the test's result
            let _ = f.join();
        }
    }
}

impl Drop for Kinderquelle {
    fn drop(&mut self) {
        self.anhalten();
    }
}
