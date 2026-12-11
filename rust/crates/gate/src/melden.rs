//! The report channel to the service (section 15.3): one line per call of `pruefe` with `--melden <ort>`, sent after the
//! decision is written. The channel is only a hint (E4): it changes neither the decision nor the limit nor the output.
//!
//! The connect and the write run in their own thread. The main thread waits for it at most 200 ms and never past the end of
//! the limit; then the program ends with the exit code of the decision, and a thread that still hangs ends with the process.
//! No `unsafe`, no signal.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::sys;

/// The longest wait for the report thread.
pub const WARTEN: Duration = Duration::from_millis(200);

/// Sends `zeile` to `ort` and waits for the report thread at most [`WARTEN`] and never past `ende`. Every failure is dropped
/// silently (section 15.3, point 6).
pub fn senden(ort: &str, zeile: String, ende: Instant) {
    let (fertig, warten) = mpsc::channel();
    let ort = ort.to_owned();
    // A thread the system does not create is dropped like every other failure (point 6): `thread::spawn` would panic, and the
    // hook of the panic would end with the exit code of a lost decision. Without the thread the sender is dropped with the
    // closure, so the wait below ends at once.
    let _ = thread::Builder::new().spawn(move || {
        #[cfg(any(test, feature = "pruefbau"))]
        crate::programm::testhalt("WB_GATE_TESTHALT_MELDEN");
        sys::melden(&ort, zeile.as_bytes());
        let _ = fertig.send(());
    });
    let grenze = frist::rest(ende).map_or(Duration::ZERO, |rest| rest.min(WARTEN));
    let _ = warten.recv_timeout(grenze);
}
