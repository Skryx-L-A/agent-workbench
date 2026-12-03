//! The messages of the event source `wb-halter` (Paket-Vertrag, OPEN 41; Halter-Vertrag, section 2.2a, "Ereignisprotokoll"):
//! one message per event id the program `werkbank-halter.exe` writes. Both events carry the line as the first insertion string,
//! so the message is `%1` and the event viewer shows exactly that line. The build script links them as a message table into
//! the program; the test `tests/meldungen.rs` compares the ids with `ereignis::ID` and `ereignis::ID_PANIK`.

/// The message of every event: the first insertion string.
pub const ZEILE: &str = "%1";

/// The ids of the source: 1 for every line of the journal and the end of the start, 2 for a caught panic.
pub const IDS: [u32; 2] = [1, 2];

/// Every message of the source, sorted by id.
#[must_use]
pub fn eintraege() -> Vec<(u32, String)> {
    IDS.iter().map(|id| (*id, ZEILE.to_owned())).collect()
}
