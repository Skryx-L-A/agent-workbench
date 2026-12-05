//! The watchdog over a program on pipes, shared by the test files that start `rangkern serve`.
//!
//! A program that does not answer would block a test for ever. The watchdog ends it and writes
//! down why, so that the test fails with the reason and not with a broken pipe. Two limits
//! apply, each ended with its own message:
//!
//! - one request: from the first byte written to the end of the answer line. A slow machine
//!   lengthens the rounds of a test, not the wait for one answer.
//! - the whole life of the program, generous: a test that hangs elsewhere does not run for ever.
//!
//! The error output of the program goes to a file, which every failure prints.

use std::fs;
use std::path::Path;
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Limits {
    pub ask: Duration,
    pub total: Duration,
}

pub const LIMITS: Limits = Limits {
    ask: Duration::from_mins(1),
    total: Duration::from_mins(15),
};

/// What the watchdog and the test thread share.
#[derive(Default)]
pub struct Watch {
    /// Since when a request waits for its answer.
    asking: Option<Instant>,
    /// Why the watchdog ended the program, once it did.
    verdict: Option<String>,
    /// The test is over: the watchdog thread ends.
    done: bool,
}

/// Starts the watchdog thread over `child`.
pub fn watchdog(child: &Arc<Mutex<Child>>, limits: Limits) -> Arc<Mutex<Watch>> {
    let watch = Arc::new(Mutex::new(Watch::default()));
    let (watched, shared) = (Arc::clone(child), Arc::clone(&watch));
    let born = Instant::now();
    std::thread::spawn(move || {
        loop {
            sleep(Duration::from_millis(50));
            let Ok(mut watch) = shared.lock() else { return };
            if watch.done {
                return;
            }
            let verdict = if born.elapsed() > limits.total {
                Some(format!(
                    "the test ran longer than {} s; the watchdog ended serve",
                    limits.total.as_secs()
                ))
            } else {
                watch
                    .asking
                    .filter(|since| since.elapsed() > limits.ask)
                    .map(|_| {
                        format!(
                            "serve did not answer within {} s; the watchdog ended serve",
                            limits.ask.as_secs()
                        )
                    })
            };
            if let Some(verdict) = verdict {
                watch.verdict = Some(verdict);
                let _ = watched.lock().map(|mut child| child.kill());
                return;
            }
        }
    });
    watch
}

/// A request waits for its answer since `since`; `None`: no request waits.
pub fn asking(watch: &Mutex<Watch>, since: Option<Instant>) {
    if let Ok(mut watch) = watch.lock() {
        watch.asking = since;
    }
}

/// The test is over: the watchdog thread ends.
pub fn finish(watch: &Mutex<Watch>) {
    if let Ok(mut watch) = watch.lock() {
        watch.done = true;
    }
}

/// Whether the watchdog ended the program, and why.
pub fn verdict(watch: &Mutex<Watch>) -> Option<String> {
    watch.lock().ok().and_then(|watch| watch.verdict.clone())
}

/// The text of a failure: what failed, why (the verdict of the watchdog, or how the program ended)
/// and the end of its error output.
pub fn report(what: &str, watch: &Mutex<Watch>, child: &Mutex<Child>, stderr: &Path) -> String {
    let verdict = verdict(watch);
    let ended = match child.lock() {
        Ok(mut child) => {
            if verdict.is_none() {
                // Not the watchdog: the program ended by itself, or it still runs.
                sleep(Duration::from_millis(100));
            }
            match child.try_wait() {
                Ok(Some(status)) => format!("serve ended with {status}"),
                _ => "serve still runs".to_string(),
            }
        }
        Err(_) => "serve is not known".to_string(),
    };
    let error_output = fs::read(stderr).unwrap_or_default();
    let from = error_output.len().saturating_sub(4000);
    format!(
        "{what}: {}\n{ended}\nerror output of serve ({}):\n{}",
        verdict.as_deref().unwrap_or("serve gave no reason"),
        stderr.display(),
        String::from_utf8_lossy(&error_output[from..]),
    )
}
