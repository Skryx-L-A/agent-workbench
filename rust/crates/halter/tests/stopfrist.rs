//! The wait hint of the stop against the stop of the holder (contract `halter`, section 2.2a, "Dienstlauf", point 6): the frame
//! reports `STOP_PENDING` with `dienstrahmen::zustand::STOP_WARTEN_MS`, the holder waits up to `pipe::STOP_FRIST` for open calls
//! after it saw the stop within `pipe::HALT_TAKT`. The frame does not know the holder, so the sum stands here.

use halter::pipe::{HALT_TAKT, STOP_FRIST};

/// The margin over deadline and tick: measured in the Windows VM 8300 ms from the stop to `SERVICE_STOPPED`, 200 ms over the
/// 8100 ms of deadline and tick (teardown and the poll of 50 ms of the measurement); 900 ms keeps 700 ms over that measurement.
const RAND_MS: u128 = 900;

#[test]
fn wartehinweis_deckt_frist_takt_und_rand() {
    let summe = STOP_FRIST.as_millis() + HALT_TAKT.as_millis() + RAND_MS;
    assert!(
        u128::from(dienstrahmen::zustand::STOP_WARTEN_MS) >= summe,
        "STOP_WARTEN_MS {} under {summe}",
        dienstrahmen::zustand::STOP_WARTEN_MS
    );
}
