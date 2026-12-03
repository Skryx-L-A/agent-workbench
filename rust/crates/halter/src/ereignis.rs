//! The lines of the holder in the Windows event log (section 2.2a, "Ereignisprotokoll"; OPEN 34, closed): source `wb-halter`, one
//! event id for every line, type error when the start ends, otherwise warning. The text is the line of the journal with the same
//! wording, without its LF. Pure; under Windows `dienstrahmen::sys::protokoll_ereignis_von` writes the event.

use dienstrahmen::ereignis::Ereignistyp;

use crate::code::Startfehler;

/// The source of the events; the installer registers it (Paket-Vertrag, Teil B3).
pub const QUELLE: &str = "wb-halter";

/// The one event id of every line of the holder (Entscheid des Orchestrators, 02.12.2026).
pub const ID: u32 = 1;

/// The id of the one event of a caught panic in a thread of the pipe: the next free id after [`ID`], the only other id of the
/// source, so that the event log can be filtered for the panic; [`ID`] stays the id of every line of the journal and of the end
/// of the start.
pub const ID_PANIK: u32 = 2;

/// The line on stderr after a caught panic in a thread of the pipe, before the process ends with 70 (`dienstrahmen::PANIK`).
pub const PANIK_ZEILE: &[u8] = b"halter.panik: Panik in einem Faden der Annahme, Ende mit 70\n";

/// The line on stderr after a caught panic in the thread of the own query (section 4, "Eigene Abfrage"), before the process
/// ends with 70: the same name `halter.panik` and the same event id [`ID_PANIK`] as [`PANIK_ZEILE`], but its own words, because
/// that thread is no thread of the accept loop and the log shall say which thread died.
pub const PANIK_ZEILE_ABFRAGE: &[u8] =
    b"halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70\n";

/// One event: its type and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ereignis {
    /// Error for the end of the start, warning for every other line.
    pub typ: Ereignistyp,
    /// The line of the journal without its LF.
    pub text: String,
}

/// The end of the start with `f` (before or after `SERVICE_RUNNING`): type error, the line `<code>: <grund>`.
#[must_use]
pub fn abbruch(f: Startfehler) -> Ereignis {
    Ereignis {
        typ: Ereignistyp::Fehler,
        text: f.zeile(),
    }
}

/// Any other line of the journal (`halter.leck_gesperrt`, `halter.kette_fehler`, `halter.modellwahl_fehler`,
/// `halter.eigenabfrage`, `halter.antwortform`, `halter.unkonfiguriert`): type warning, the line without its LF. Bytes that are no
/// UTF-8 become U+FFFD (every line of the holder is ASCII).
#[must_use]
pub fn zeile(z: &[u8]) -> Ereignis {
    let ohne_lf = z.strip_suffix(b"\n").unwrap_or(z);
    Ereignis {
        typ: Ereignistyp::Warnung,
        text: String::from_utf8_lossy(ohne_lf).into_owned(),
    }
}

/// The event of a caught panic in a thread of the pipe: type error (the process ends), the text of [`PANIK_ZEILE`] without its
/// LF; it goes out with [`ID_PANIK`].
#[must_use]
pub fn panik() -> Ereignis {
    panik_von(PANIK_ZEILE)
}

/// The event of a caught panic in the thread of the own query: type error, the text of [`PANIK_ZEILE_ABFRAGE`] without its LF;
/// it goes out with [`ID_PANIK`].
#[must_use]
pub fn panik_abfrage() -> Ereignis {
    panik_von(PANIK_ZEILE_ABFRAGE)
}

/// The event of a caught panic with the line `z`: type error, the line without its LF.
#[must_use]
pub fn panik_von(z: &[u8]) -> Ereignis {
    Ereignis {
        typ: Ereignistyp::Fehler,
        text: zeile(z).text,
    }
}

/// The end of the start for the frame of the service: the line and the exit code, which the frame reports as the
/// service-specific code (section 2.2a, "Dienstrahmen").
#[must_use]
pub fn rahmenfehler(f: Startfehler) -> dienstrahmen::Startfehler {
    let (code, _, _) = f.teile();
    dienstrahmen::Startfehler {
        zeile: f.zeile(),
        code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The end of the start is an error with the line of the code; each code of the start keeps its exit code for the frame.
    #[test]
    fn abbruch_ist_fehler() {
        for (f, code, text) in [
            (
                Startfehler::Konfig,
                78,
                "halter.konfig: Konfiguration ungueltig",
            ),
            (
                Startfehler::KetteRechte,
                78,
                "halter.kette_rechte: Kette nicht schreibbar",
            ),
            (
                Startfehler::PipeBelegt,
                74,
                "halter.pipe_belegt: Endpunkt schon belegt",
            ),
            (Startfehler::Intern, 70, "halter.intern: interner Fehler"),
            (
                Startfehler::Kernabbild,
                5,
                "halter.kernabbild: Kernabbild nicht abschirmbar",
            ),
            (Startfehler::Aufruf, 64, "halter.aufruf: falscher Aufruf"),
        ] {
            assert_eq!(
                abbruch(f),
                Ereignis {
                    typ: Ereignistyp::Fehler,
                    text: text.to_owned()
                }
            );
            assert_eq!(
                rahmenfehler(f),
                dienstrahmen::Startfehler {
                    zeile: text.to_owned(),
                    code
                }
            );
        }
    }

    /// Every other line is a warning, with the same wording and without its LF; a line without LF stays whole.
    #[test]
    fn jede_andere_zeile_ist_warnung() {
        assert_eq!(
            zeile(b"halter.unkonfiguriert: Startkonfiguration, bedient niemanden\n"),
            Ereignis {
                typ: Ereignistyp::Warnung,
                text: "halter.unkonfiguriert: Startkonfiguration, bedient niemanden".to_owned()
            }
        );
        assert_eq!(zeile(b"halter.leck_gesperrt").text, "halter.leck_gesperrt");
        // only one LF at the end goes
        assert_eq!(zeile(b"a\n\n").text, "a\n");
        assert_eq!(zeile(b"\xff\n").text, "\u{fffd}");
    }

    /// Source and id as decided.
    #[test]
    fn quelle_und_id() {
        assert_eq!(QUELLE, "wb-halter");
        assert_eq!(ID, 1);
        assert_eq!(ID_PANIK, 2);
    }

    /// The panic of a thread of the pipe: an error with the line without its LF.
    #[test]
    fn panik_ist_fehler() {
        assert_eq!(
            panik(),
            Ereignis {
                typ: Ereignistyp::Fehler,
                text: "halter.panik: Panik in einem Faden der Annahme, Ende mit 70".to_owned()
            }
        );
        assert_eq!(
            panik_abfrage(),
            Ereignis {
                typ: Ereignistyp::Fehler,
                text: "halter.panik: Panik im Faden der eigenen Abfrage, Ende mit 70".to_owned()
            }
        );
    }
}
