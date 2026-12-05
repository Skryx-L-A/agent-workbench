//! The client of the pipe `\\.\pipe\wb-modellweg` for the exit (the checking part of mode 2, CA3) and what the exit makes of
//! each outcome (contract 8, section 17a.10, point 4 "Client-Prüfung im Ausgang" and point 5 "Was der Ausgang daraus macht").
//!
//! The exit opens one connection per request (and per bound target in step 3 of its start) with [`verbinden`]: `peerkanal`
//! checks the owner of the pipe instance against the SID of `NT SERVICE\wb-modellweg` before any byte goes out. On a busy pipe
//! `peerkanal` waits with `WaitNamedPipeW` at most until [`FRIST`] and then gives up; point 5 asks for no wait at all, which
//! `peerkanal` does not offer, so the shortest limit stands in for it. The failures come back as a [`Lage`];
//! [`beim_start`] and [`im_betrieb`] give the exit code or the status, the code and who writes the line. Pure but for
//! [`verbinden`], whose Windows call is `peerkanal`; on Unix the same function reaches a socket of `peerkanal`, so a stand-in
//! of the service tests it on every Unix system.

use std::time::Duration;

use peerkanal::{ClientVorgabe, Code as PkCode, Erwartet, Kanalname, Sid, Verbindung};

use super::zeilen::{DIENST, PIPE};

/// The limit of [`verbinden`]: the shortest of `peerkanal`, so that a busy pipe is waited for at most this long (point 5,
/// step 3). It covers the hello as well; the service answers it at once.
pub const FRIST: Duration = Duration::from_millis(500);

/// The outcome of the pipe as the exit sees it, one per row of the table "Was der Ausgang daraus macht".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    /// The pipe closes before the answer to `dienstteil.sitzung` without a byte (the limit per person).
    GeschlossenOhneByte,
    /// `ERROR_PIPE_BUSY` (231): all instances are taken.
    PipeBesetzt,
    /// The pipe does not exist (error 2), or the system refuses it.
    PipeFehlt,
    /// The owner of the pipe instance is not the SID of `NT SERVICE\wb-modellweg`.
    BesitzerFalsch,
    /// `mw.teile_weichen_ab` on `dienstteil.sitzung`.
    SitzungAbgelehnt,
    /// `mw.protokoll_fremd` on `dienstteil.sitzung`.
    ProtokollFremd,
    /// `mw.teile_weichen_ab` on the request.
    AnfrageAbgelehnt,
    /// `mw.protokoll_fehlt`: the service could not append its line.
    ProtokollFehlt,
    /// A line with a code `halter.*` before `beginn`.
    HalterCodeVorBeginn,
    /// `ende` with a code `halter.*` after `beginn`.
    HalterCodeNachBeginn,
    /// `mw.halter_fehlt` from the service.
    HalterFehlt,
    /// `mw.halter_unecht` from the service.
    HalterUnecht,
    /// `mw.halter_fehler` from the service.
    HalterFehler,
    /// `mw.halter_frist` from the service.
    HalterFrist,
    /// No line `beginn` and no code within 610 s at the exit.
    FristAusgang,
    /// `mw.intern` from the service.
    Intern,
    /// A break of the pipe without a code, an unreadable line, or a code outside this list.
    Abriss,
}

/// What the exit does at its start (step 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The start ends with this exit and code.
    Ende(u8, &'static str),
    /// The code of the holder goes after the mapping of section 13.5, step 3 (`halter.vertreter` like
    /// `halter.kein_schluessel`).
    NachAbschnitt13_5,
}

/// Who writes the line of the request (B4, point 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schreiber {
    /// The exit.
    Ausgang,
    /// The service.
    Dienstteil,
    /// Nobody (`mw.protokoll_fehlt`).
    Keiner,
}

/// What the exit answers in operation (a request in the tunnel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Betrieb {
    /// The status and the fixed body of the code to the harness, and the writer of the line.
    Antwort(u16, &'static str, Schreiber),
    /// After the mapping of section 5.1 (a code of the holder before `beginn`; the service writes the line).
    NachAbschnitt5_1(Schreiber),
    /// After section 5.1, error after `beginn` (the exit writes the line).
    NachBeginn(Schreiber),
}

/// The start of the exit for `l`; `None` where the row has no start (only in operation).
#[must_use]
pub fn beim_start(l: Lage) -> Option<Start> {
    use Lage as L;
    Some(match l {
        L::GeschlossenOhneByte | L::PipeBesetzt | L::PipeFehlt => {
            Start::Ende(75, "mw.dienstteil_fehlt")
        }
        L::BesitzerFalsch => Start::Ende(78, "mw.dienstteil_unecht"),
        L::SitzungAbgelehnt | L::Intern | L::Abriss => Start::Ende(78, "mw.dienstteil_fehler"),
        L::ProtokollFremd => Start::Ende(78, "mw.protokoll_fremd"),
        L::HalterCodeVorBeginn => Start::NachAbschnitt13_5,
        L::HalterFehlt => Start::Ende(75, "mw.halter_fehlt"),
        L::HalterUnecht => Start::Ende(78, "mw.halter_unecht"),
        L::HalterFehler => Start::Ende(78, "mw.halter_fehler"),
        L::HalterFrist | L::FristAusgang => Start::Ende(75, "mw.halter_frist"),
        L::AnfrageAbgelehnt | L::ProtokollFehlt | L::HalterCodeNachBeginn => return None,
    })
}

/// The answer of the exit in operation for `l`; `None` where the row has no operation (only at the start).
#[must_use]
pub fn im_betrieb(l: Lage) -> Option<Betrieb> {
    use Betrieb::Antwort as A;
    use Lage as L;
    use Schreiber::{Ausgang, Dienstteil, Keiner};
    Some(match l {
        L::GeschlossenOhneByte | L::PipeBesetzt => A(429, "mw.ausgelastet", Ausgang),
        L::PipeFehlt | L::BesitzerFalsch | L::Intern | L::Abriss => {
            A(502, "mw.dienstteil_fehler", Ausgang)
        }
        L::SitzungAbgelehnt => A(502, "mw.teile_weichen_ab", Ausgang),
        L::ProtokollFremd => A(503, "mw.protokoll_fremd", Ausgang),
        L::AnfrageAbgelehnt => A(502, "mw.teile_weichen_ab", Dienstteil),
        L::ProtokollFehlt => A(503, "mw.protokoll_fehlt", Keiner),
        L::HalterCodeVorBeginn => Betrieb::NachAbschnitt5_1(Dienstteil),
        L::HalterCodeNachBeginn => Betrieb::NachBeginn(Ausgang),
        L::HalterFehler => A(502, "mw.halter_fehler", Dienstteil),
        L::HalterFrist => A(504, "mw.halter_frist", Dienstteil),
        L::FristAusgang => A(504, "mw.halter_frist", Ausgang),
        L::HalterFehlt | L::HalterUnecht => return None,
    })
}

/// The outcome of an own error line of the service with `code`, on the session line (`auf_sitzung`) or on the request. A code
/// outside the table of point 5 is a break.
#[must_use]
pub fn lage_von_code(code: &str, auf_sitzung: bool) -> Lage {
    match code {
        "mw.teile_weichen_ab" if auf_sitzung => Lage::SitzungAbgelehnt,
        "mw.teile_weichen_ab" => Lage::AnfrageAbgelehnt,
        "mw.protokoll_fremd" => Lage::ProtokollFremd,
        "mw.protokoll_fehlt" => Lage::ProtokollFehlt,
        "mw.halter_fehlt" => Lage::HalterFehlt,
        "mw.halter_unecht" => Lage::HalterUnecht,
        "mw.halter_fehler" => Lage::HalterFehler,
        "mw.halter_frist" => Lage::HalterFrist,
        "mw.intern" => Lage::Intern,
        c if c.starts_with("halter.") => Lage::HalterCodeVorBeginn,
        _ => Lage::Abriss,
    }
}

/// The outcome of a failed [`verbinden`] from the code of `peerkanal` and the error of the system: busy (231) and a refusal
/// after the hello (the limit per person) are [`Lage::PipeBesetzt`] and [`Lage::GeschlossenOhneByte`]; a wrong or unreadable
/// owner is [`Lage::BesitzerFalsch`]; everything else, a missing pipe among it, is [`Lage::PipeFehlt`].
#[must_use]
pub fn lage_von_fehler(f: &peerkanal::Fehler) -> Lage {
    match f.code {
        PkCode::NichtErreichbar if f.os_fehler == Some(231) => Lage::PipeBesetzt,
        PkCode::Abgewiesen => Lage::GeschlossenOhneByte,
        PkCode::FalscherServer | PkCode::ServerUnmessbar => Lage::BesitzerFalsch,
        _ => Lage::PipeFehlt,
    }
}

/// The settings of the client under Windows: `\\.\pipe\wb-modellweg`, the owner the SID of `NT SERVICE\wb-modellweg` (computed
/// as the system does, `peerkanal::Sid::dienst`), the limit [`FRIST`].
///
/// # Errors
/// Never for the fixed names; a `peerkanal` error otherwise.
pub fn vorgabe() -> Result<ClientVorgabe, peerkanal::Fehler> {
    Ok(ClientVorgabe {
        name: Kanalname::neu(PIPE)?,
        erwartet: Erwartet::Windows {
            sid: Sid::dienst(DIENST)?,
        },
        frist: FRIST,
        unix_ordner: None,
    })
}

/// Opens one connection to the service with the check of the owner before the first byte (point 4), with the settings `v`
/// (under Windows [`vorgabe`]; a test names a Unix socket of `peerkanal` and its uid).
///
/// # Errors
/// The [`Lage`] of [`lage_von_fehler`].
pub fn verbinden_mit(v: &ClientVorgabe) -> Result<Verbindung, Lage> {
    peerkanal::verbinden(v).map_err(|f| lage_von_fehler(&f))
}

/// [`verbinden_mit`] with [`vorgabe`].
///
/// # Errors
/// The [`Lage`] of [`lage_von_fehler`].
pub fn verbinden() -> Result<Verbindung, Lage> {
    verbinden_mit(&vorgabe().map_err(|f| lage_von_fehler(&f))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fehler_von_peerkanal() {
        let f = |code, os_fehler| peerkanal::Fehler { code, os_fehler };
        assert_eq!(
            lage_von_fehler(&f(PkCode::NichtErreichbar, Some(231))),
            Lage::PipeBesetzt
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::NichtErreichbar, Some(2))),
            Lage::PipeFehlt
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::NichtErreichbar, None)),
            Lage::PipeFehlt
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::ZugriffVerweigert, Some(5))),
            Lage::PipeFehlt
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::FalscherServer, None)),
            Lage::BesitzerFalsch
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::ServerUnmessbar, None)),
            Lage::BesitzerFalsch
        );
        assert_eq!(
            lage_von_fehler(&f(PkCode::Abgewiesen, None)),
            Lage::GeschlossenOhneByte
        );
    }

    #[test]
    fn codes_der_zeile() {
        assert_eq!(
            lage_von_code("mw.teile_weichen_ab", true),
            Lage::SitzungAbgelehnt
        );
        assert_eq!(
            lage_von_code("mw.teile_weichen_ab", false),
            Lage::AnfrageAbgelehnt
        );
        assert_eq!(
            lage_von_code("halter.vertreter", false),
            Lage::HalterCodeVorBeginn
        );
        assert_eq!(lage_von_code("mw.fremd", false), Lage::Abriss);
        for (c, l) in [
            ("mw.protokoll_fremd", Lage::ProtokollFremd),
            ("mw.protokoll_fehlt", Lage::ProtokollFehlt),
            ("mw.halter_fehlt", Lage::HalterFehlt),
            ("mw.halter_unecht", Lage::HalterUnecht),
            ("mw.halter_fehler", Lage::HalterFehler),
            ("mw.halter_frist", Lage::HalterFrist),
            ("mw.intern", Lage::Intern),
        ] {
            assert_eq!(lage_von_code(c, false), l, "{c}");
        }
    }

    #[test]
    fn vorgabe_unter_windows() {
        let v = vorgabe().expect("feste Namen");
        assert_eq!(v.name.als_str(), "wb-modellweg");
        assert_eq!(
            v.erwartet,
            Erwartet::Windows {
                sid: Sid::dienst("wb-modellweg").expect("Form")
            }
        );
        assert!(v.unix_ordner.is_none());
    }
}
