//! The client side of the admin helper, pure (contract `windows-einschluss`, section "Admin-Helfer (`helfer`)", and the addendum
//! "Netzgrenze je AppContainer-SID (Schritt N1)", points 3 and 6): the request line the service sends, and what an answer line
//! means for the control pipe. The transport (the pipe `\\.\pipe\wb-helfer`, the limit of 3 s, the check of the server) is the
//! system part ([`super::System::helfer`]); this module decides on every system, so its cases and mutants run on the Linux gate.
//!
//! Two rules carry the safety of this side:
//!
//! - `SETZE` comes only after the lasting block of the SID stands and was read back (point 3); no usable answer is stage 16
//!   (`dienst.helfer_fehlt`): the block stands, the exception not.
//! - After `ENTFERNE` the service reads the list of the loopback exceptions itself and proves that the SID is gone. Only then
//!   does it delete the block. This read is security bearing: the answer of the helper alone is never trusted, since an answer
//!   `OK entfernt` from a process that is not the helper would otherwise leave an exception without its block.

use std::time::Duration;

use crate::antwort::Code;

/// The pipe of the admin helper.
pub const PIPE: &str = r"\\.\pipe\wb-helfer";

/// The limit of one exchange with the helper, from the open to the LF of the answer (contract: "kein LF binnen 3 s").
pub const FRIST: Duration = Duration::from_secs(3);

/// A request of the service.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Befehl {
    /// `SETZE <sid>`: the SID enters the list of the loopback exceptions.
    Setze,
    /// `ENTFERNE <sid>`: the SID leaves it.
    Entferne,
}

/// The request line without its LF: `SETZE <sid>` or `ENTFERNE <sid>`.
#[must_use]
pub fn zeile(befehl: Befehl, sid: &str) -> String {
    let wort = match befehl {
        Befehl::Setze => "SETZE",
        Befehl::Entferne => "ENTFERNE",
    };
    format!("{wort} {sid}")
}

/// One answer line of the helper, read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Antwort {
    /// `OK gesetzt vorher=0|1`.
    Gesetzt,
    /// `OK entfernt vorher=0|1`.
    Entfernt,
    /// `ABGELEHNT <grund>`, or any other line: the helper did not do what was asked.
    Anders,
}

/// Reads one answer line, without its LF. Only the four lines of success are success; everything else, also an `OK` with
/// another tail, is [`Antwort::Anders`].
#[must_use]
pub fn lesen(roh: &[u8]) -> Antwort {
    match roh {
        b"OK gesetzt vorher=0" | b"OK gesetzt vorher=1" => Antwort::Gesetzt,
        b"OK entfernt vorher=0" | b"OK entfernt vorher=1" => Antwort::Entfernt,
        _ => Antwort::Anders,
    }
}

/// What the answer to `SETZE` means for `projekt_neu`: success only for `OK gesetzt`. No answer at all (`None`: no pipe, no
/// line within [`FRIST`], or a server that fails the check) is stage 16, `dienst.helfer_fehlt`; a line that is no success is
/// stage 18, `dienst.intern`. In both cases the block stays and no exception arises.
///
/// # Errors
/// [`Code::HelferFehlt`] or [`Code::Intern`].
pub fn gesetzt(antwort: Option<&[u8]>) -> Result<(), Code> {
    match antwort.map(lesen) {
        Some(Antwort::Gesetzt) => Ok(()),
        Some(_) => Err(Code::Intern),
        None => Err(Code::HelferFehlt),
    }
}

/// What the answer to `ENTFERNE` and the list read afterwards mean for `projekt_loeschen`: success only for `OK entfernt` and a
/// list that was read and does not hold `sid`. Anything else is stage 17, `dienst.ausnahme_bleibt`, and the block stays.
///
/// # Errors
/// [`Code::AusnahmeBleibt`].
pub fn entfernt(antwort: Option<&[u8]>, liste: Option<&[String]>, sid: &str) -> Result<(), Code> {
    let gemeldet = antwort.map(lesen) == Some(Antwort::Entfernt);
    let nachgelesen = liste.is_some_and(|l| l.iter().all(|s| s != sid));
    if gemeldet && nachgelesen {
        Ok(())
    } else {
        Err(Code::AusnahmeBleibt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

    #[test]
    fn die_zeilen_der_anfrage() {
        assert_eq!(zeile(Befehl::Setze, SID), "SETZE S-1-15-2-1-2-3-4-5-6-7");
        assert_eq!(
            zeile(Befehl::Entferne, SID),
            "ENTFERNE S-1-15-2-1-2-3-4-5-6-7"
        );
    }

    #[test]
    fn nur_die_vier_erfolgszeilen_sind_erfolg() {
        assert_eq!(lesen(b"OK gesetzt vorher=0"), Antwort::Gesetzt);
        assert_eq!(lesen(b"OK gesetzt vorher=1"), Antwort::Gesetzt);
        assert_eq!(lesen(b"OK entfernt vorher=0"), Antwort::Entfernt);
        assert_eq!(lesen(b"OK entfernt vorher=1"), Antwort::Entfernt);
        for anders in [
            &b"ABGELEHNT ohne_sperre"[..],
            b"ABGELEHNT intern",
            b"OK gesetzt vorher=2",
            b"OK gesetzt",
            b"OK gesetzt vorher=0\n",
            b"ok gesetzt vorher=0",
            b"",
        ] {
            assert_eq!(lesen(anders), Antwort::Anders, "{anders:?}");
        }
    }

    #[test]
    fn setze_stufe_16_nur_ohne_antwort() {
        assert_eq!(gesetzt(Some(b"OK gesetzt vorher=0")), Ok(()));
        assert_eq!(gesetzt(None), Err(Code::HelferFehlt));
        assert_eq!(gesetzt(Some(b"ABGELEHNT ohne_sperre")), Err(Code::Intern));
        // the answer of the other request is no success of this one
        assert_eq!(gesetzt(Some(b"OK entfernt vorher=1")), Err(Code::Intern));
    }

    #[test]
    fn entferne_braucht_antwort_und_liste() {
        let ohne = vec!["S-1-15-2-9-9-9-9-9-9-9".to_owned()];
        let mit = vec![ohne[0].clone(), SID.to_owned()];
        assert_eq!(
            entfernt(Some(b"OK entfernt vorher=1"), Some(&ohne), SID),
            Ok(())
        );
        assert_eq!(
            entfernt(Some(b"OK entfernt vorher=0"), Some(&[]), SID),
            Ok(())
        );
        // the helper says removed, but the list still holds the SID: the read decides (security bearing)
        assert_eq!(
            entfernt(Some(b"OK entfernt vorher=1"), Some(&mit), SID),
            Err(Code::AusnahmeBleibt)
        );
        // the list cannot be read: fail closed
        assert_eq!(
            entfernt(Some(b"OK entfernt vorher=1"), None, SID),
            Err(Code::AusnahmeBleibt)
        );
        // no answer, or a refusal, even with a clean list
        assert_eq!(entfernt(None, Some(&ohne), SID), Err(Code::AusnahmeBleibt));
        assert_eq!(
            entfernt(Some(b"ABGELEHNT intern"), Some(&ohne), SID),
            Err(Code::AusnahmeBleibt)
        );
        assert_eq!(
            entfernt(Some(b"OK gesetzt vorher=0"), Some(&ohne), SID),
            Err(Code::AusnahmeBleibt)
        );
    }
}
