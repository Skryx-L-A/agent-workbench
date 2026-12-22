//! The index run-back of the document trust rating: the reader of a vector index (`vektorindex`, over HTTP, a key only
//! over `https` or to the loopback address) and the plan that saves every change on disk before the index receives it
//! (`nachlauf`). The program `dokumentvertrauen` (`src/main.rs`) replays recorded cases against the core.

#![allow(
    missing_docs,
    unused_qualifications,
    clippy::pedantic,
    clippy::unwrap_used,
    reason = "the run-back is taken over with its tests, which unwrap; the names and the order of operations are those of the Python model"
)]

pub mod nachlauf;
pub mod vektorindex;
