//! The messages of the event source `wb-plattform` (Paket-Vertrag, OPEN 41): one message per event id the program
//! `wb-plattform.exe` writes. The build script links them as a message table into the program; the test
//! `tests/meldungen.rs` compares the ids with those of the crate.
//!
//! - The service (`src/ereignis.rs`) writes its line as the first insertion string: the message is `%1`, so the event viewer
//!   shows exactly that line. Ids 12 (stage 12), 70 (poisoned lock), 99 (suppressed lines), 101 to 118 (one per refusal code).
//! - The setup (`src/einrichten.rs`, `ereignis_id`) writes 200 plus its exit code, with 8 bytes of data (the Win32 code and
//!   the number of the mode), and the fixed line of its id from this table as the first insertion string
//!   (`einrichten::ereignis_zeile`; the crate compiles this file as a module, so line and resource never differ). Thus a
//!   message file that reports `%1` per id shows the same line as the resource. alt: "without a text". Its message is a
//!   fixed line per exit code; every id from 200 to 299 has one, so that also a code without its own meaning shows a line.
//!   The text is ASCII, like every line of the service, and holds no `%`, so a viewer expands nothing in it. 299 is the event
//!   right before a folder of the data of the holder is deleted, with 12 bytes of data (the number of entries, the folder, the
//!   mode); the exit code 99 stays reserved for it.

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
/// alt: ten codes, without 74 (entries of the filter engine, decision of the orchestrator, 03.12.2026). The line of 0 names
/// the Win32 code 1060 in the data (`einrichten::OHNE_DIENST`); alt: "ohne Fehler".
pub const BEDEUTUNG: [(u8, &str); 11] = [
    (
        0,
        "ohne Fehler; Win32-Code 1060 bei --entfernen: Dienst wb-plattform fehlte, seine Eintraege der Filter-Engine \
         blieben",
    ),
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
    (
        74,
        "Eintraege der Filter-Engine nicht entfernt (--entfernen), die Ordner gingen trotzdem",
    ),
    (77, "Prozess laeuft nicht als SYSTEM"),
    (78, "Ladepruefung der C-Laufzeit rot"),
];

/// The fixed line of the setup for the exit code `code`; it names the numbers of the five modes (`einrichten::Modus::nummer`).
/// alt: four modes, without `5 --entfernen --alles`.
#[must_use]
pub fn einrichtung(code: u8) -> String {
    let bedeutung = BEDEUTUNG
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("ohne eigene Bedeutung", |(_, b)| b);
    format!(
        "wb-plattform --einrichten oder --entfernen: Ende mit {code}, {bedeutung}. Daten: Win32-Code, dann Nummer des Modus \
         (1 --einrichten, 2 --einrichten --erst, 3 --entfernen, 4 --entfernen --rollback, 5 --entfernen --alles), je 32 Bit \
         little endian."
    )
}

/// The id of the event right before the setup deletes a folder of the data of the holder (`einrichten::LOESCHEN_ID`): 200
/// plus the exit code 99, which the setup never ends with.
pub const LOESCHEN: u32 = 299;

/// The fixed line of the event [`LOESCHEN`]; its data are three 32-bit numbers (`einrichten::loeschdaten`).
pub const LOESCHEN_TEXT: &str = "wb-plattform --entfernen: ein Datenordner des Halters wird jetzt endgueltig geloescht. Daten: Zahl \
     der Eintraege unter dem Ordner, Nummer des Ordners (1 geheim, 2 protokoll, 3 modellwahl), dann Nummer des Modus \
     (4 --entfernen --rollback, 5 --entfernen --alles), je 32 Bit little endian.";

/// Every message of the source, sorted by id. 299 is the line [`LOESCHEN_TEXT`]; alt: the line of exit code 99 like every
/// other id from 200 to 299.
#[must_use]
pub fn eintraege() -> Vec<(u32, String)> {
    let mut alle: Vec<(u32, String)> = DIENST.iter().map(|id| (*id, ZEILE.to_owned())).collect();
    for id in BASIS..=ENDE {
        let code = u8::try_from(id - BASIS).expect("the range holds 100 codes");
        let text = if id == LOESCHEN {
            LOESCHEN_TEXT.to_owned()
        } else {
            einrichtung(code)
        };
        alle.push((id, text));
    }
    alle
}
