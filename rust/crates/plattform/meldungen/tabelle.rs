//! The messages of the event source `wb-plattform` (Paket-Vertrag, OPEN 41): one message per event id the program
//! `wb-plattform.exe` writes. The build script links them as a message table into the program; the test
//! `tests/meldungen.rs` compares the ids with those of the crate.
//!
//! - The service (`src/ereignis.rs`) writes its line as the first insertion string: the message is `%1`, so the event viewer
//!   shows exactly that line. Ids 12 (stage 12), 70 (poisoned lock), 99 (suppressed lines), 101 to 118 (one per refusal code).
//! - The setup (`src/einrichten.rs`, `ereignis_id`) writes 200 plus its exit code, without a text, with 8 bytes of data (the
//!   Win32 code and the number of the mode). Its message is a fixed line per exit code; every id from 200 to 299 has one, so
//!   that also a code without its own meaning shows a line. The text is ASCII, like every line of the service.

/// The message of every event of the service: the first insertion string.
pub const ZEILE: &str = "%1";

/// The ids of the service with the message [`ZEILE`].
pub const DIENST: [u32; 21] = [
    12, 70, 99, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116,
    117, 118,
];

/// The first event id of the setup (`einrichten::EREIGNIS_BASIS`).
pub const BASIS: u32 = 200;
/// The last event id of the setup with a message: the range 200 to 299 of the contract.
pub const ENDE: u32 = 299;

/// The exit codes of the setup with their own meaning (module documentation of `src/einrichten.rs`).
pub const BEDEUTUNG: [(u8, &str); 10] = [
    (0, "ohne Fehler"),
    (1, "Fehler des Dienstrahmens"),
    (5, "Suche nach Bibliotheken nicht gesetzt (dllsuche)"),
    (64, "unbekannter Aufruf"),
    (69, "nicht unter Windows"),
    (
        70,
        "Aufruf des Systems gescheitert oder zurueckgelesener Wert weicht ab",
    ),
    (
        71,
        "Dienst fehlt, oder ein Ort ist umgelenkt oder nicht wie im Vertrag",
    ),
    (73, "Ebene oder Ordner besteht schon (--erst)"),
    (77, "Prozess laeuft nicht als SYSTEM"),
    (78, "Ladepruefung der C-Laufzeit rot"),
];

/// The fixed line of the setup for the exit code `code`.
#[must_use]
pub fn einrichtung(code: u8) -> String {
    let bedeutung = BEDEUTUNG
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("ohne eigene Bedeutung", |(_, b)| b);
    format!(
        "wb-plattform --einrichten oder --entfernen: Ende mit {code}, {bedeutung}. Daten: Win32-Code, dann Nummer des Modus \
         (1 --einrichten, 2 --einrichten --erst, 3 --entfernen, 4 --entfernen --rollback), je 32 Bit little endian."
    )
}

/// Every message of the source, sorted by id.
#[must_use]
pub fn eintraege() -> Vec<(u32, String)> {
    let mut alle: Vec<(u32, String)> = DIENST.iter().map(|id| (*id, ZEILE.to_owned())).collect();
    for id in BASIS..=ENDE {
        let code = u8::try_from(id - BASIS).expect("the range holds 100 codes");
        alle.push((id, einrichtung(code)));
    }
    alle
}
