//! "Lauf starten" under Windows (contract 1, "Plattformen in Fassung 1"): the order of [`crate::ablauf_win`] against the system
//! [`Echt`], whose every call goes through `winsys`. Steps 0 to 2 run; the start ends at the first step whose Windows form is
//! missing ([`crate::plattform::luecke`]). This program makes no file and no folder of its own and starts no child.
//!
//! Each step lays its calls of the system into functions of its own below [`Echt`], in a section of its own before the tests,
//! so that steps built side by side touch different places.

use std::ffi::OsString;
use std::path::Path;

use crate::ablauf_win::{Meldeweg, Oeffnen, WinSystem};
use crate::fehler::Fehler;

/// The whole program under Windows. `args` are the arguments without the program name, `namen` the names of the own
/// environment. Returns the fault that ends the start; there is no other way out.
#[must_use]
pub fn lauf<I>(args: &[OsString], namen: I) -> Fehler
where
    I: IntoIterator<Item = OsString>,
{
    crate::ablauf_win::lauf(&Echt, args, namen)
}

/// The system of the start under Windows: every call goes through `winsys`, none of them holds `unsafe` here.
#[derive(Debug, Clone, Copy, Default)]
pub struct Echt;

impl WinSystem for Echt {
    type Klient = Klient;
    type Datei = std::fs::File;

    fn verbinden(&self, pfad: &Path) -> Option<Klient> {
        meldung_verbinden(pfad)
    }

    fn startdatei_oeffnen(&self, pfad: &Path) -> Result<std::fs::File, Oeffnen> {
        startdatei_oeffnen(pfad)
    }
}

// ---- Steps 1 and 2: the report and the start file --------------------------------------------------------------------------

/// The connection of the report: the `AF_UNIX` client of `winsys`.
#[derive(Debug)]
pub struct Klient(winsys::UnixKlient);

impl Meldeweg for Klient {
    fn schreiben(&mut self, zeile: &[u8]) {
        // best effort: a service that is gone changes nothing about the code
        let _ = self.0.schreiben(zeile, crate::ablauf_win::MELDEN_FRIST);
    }
}

/// Step 1: connects to the socket of the service; `winsys` checks its parent folder first (own like 0700, not redirected).
fn meldung_verbinden(pfad: &Path) -> Option<Klient> {
    winsys::UnixKlient::verbinden(pfad).ok().map(Klient)
}

/// Step 2: the start file as an own file (`winsys::eigen_oeffnen` with `Art::Datei`, open for reading).
fn startdatei_oeffnen(pfad: &Path) -> Result<std::fs::File, Oeffnen> {
    winsys::eigen_oeffnen(pfad, winsys::Art::Datei, true).map_err(oeffnen_von)
}

/// The refusal of step 2 for an error of `winsys`. An error the check does not name (no system, an error of another call) is
/// an error of the system, so the file counts as unreadable; both end with 66.
fn oeffnen_von(f: winsys::Fehler) -> Oeffnen {
    match f {
        winsys::Fehler::Fremd => Oeffnen::Fremd,
        winsys::Fehler::Offen => Oeffnen::Offen,
        winsys::Fehler::Umgelenkt => Oeffnen::Umgelenkt,
        winsys::Fehler::Art => Oeffnen::Art,
        winsys::Fehler::Form => Oeffnen::Form,
        winsys::Fehler::Fehlt => Oeffnen::Fehlt,
        _ => Oeffnen::Os,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{lauf, oeffnen_von};
    use crate::ablauf_win::Oeffnen;
    use crate::fehler::Fehler;

    fn os(w: &[&str]) -> Vec<OsString> {
        w.iter().map(OsString::from).collect()
    }

    const START: &str = r"C:\heim\beispiel\start.json";
    const SOCKEL: &str = r"C:\heim\beispiel\meldung.sock";

    #[test]
    fn step_0_ends_with_a_tls_variable() {
        let f = lauf(&os(&[START]), os(&["PATH", "SSL_CERT_FILE"]));
        assert_eq!(f, Fehler::TlsUmgebung);
        assert_eq!(f.zeile(), "lauf.tls_umgebung: TLS-Umgebung gesetzt\n");
    }

    #[test]
    fn step_1_ends_with_a_wrong_call() {
        for schlecht in [
            &[][..],
            &[START, START][..],
            &["--meldung", r"heim\relativ.sock", START][..],
            &["--worker", START][..],
        ] {
            let f = lauf(&os(schlecht), os(&["PATH"]));
            assert_eq!(f, Fehler::Aufruf, "{schlecht:?}");
            assert_eq!(f.exitcode(), 64);
        }
    }

    /// The socket of the example does not exist (its folder is missing), so the report cannot connect: 69, and the start file
    /// is never opened.
    #[test]
    fn with_the_report_and_no_listener_step_1_ends_with_69() {
        for args in [
            &["--meldung", SOCKEL, START][..],
            &["--meldung", SOCKEL, "--worker", START][..],
        ] {
            let f = lauf(&os(args), os(&["PATH"]));
            assert_eq!(f, Fehler::MeldungFehlt, "{args:?}");
            assert_eq!(f.exitcode(), 69);
            assert_eq!(
                f.zeile(),
                "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich\n"
            );
        }
    }

    /// The start file of the example does not exist: step 2 ends with 66 `lauf.datei_unlesbar`.
    #[test]
    fn without_the_report_a_missing_start_file_ends_step_2_with_66() {
        let f = lauf(&os(&[START]), os(&["PATH"]));
        assert_eq!(f, Fehler::DateiUnlesbar);
        assert_eq!(f.exitcode(), 66);
        assert_eq!(f.zeile(), "lauf.datei_unlesbar: Startdatei nicht lesbar\n");
    }

    /// Every error of `winsys` has its refusal of step 2.
    #[test]
    fn every_error_of_winsys_has_its_refusal() {
        use winsys::Fehler as W;
        for (w, o) in [
            (W::Fremd, Oeffnen::Fremd),
            (W::Offen, Oeffnen::Offen),
            (W::Umgelenkt, Oeffnen::Umgelenkt),
            (W::Art, Oeffnen::Art),
            (W::Form, Oeffnen::Form),
            (W::Fehlt, Oeffnen::Fehlt),
            (W::Os(5), Oeffnen::Os),
            (W::System, Oeffnen::Os),
            (W::Besteht, Oeffnen::Os),
            (W::Zurueckgelesen, Oeffnen::Os),
        ] {
            assert_eq!(oeffnen_von(w), o, "{w:?}");
        }
    }
}
