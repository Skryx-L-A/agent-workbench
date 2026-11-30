//! "Lauf starten" under Windows (contract 1, "Plattformen in Fassung 1"): steps 0 and 1 as under Unix, then the end at
//! the first step whose Windows form is missing ([`crate::plattform::luecke`]). This program never opens the start file,
//! never makes a file, a folder or a connection and never starts a child.

use std::ffi::OsString;

use crate::fehler::Fehler;
use crate::plattform::{System, luecke};

/// The whole program under Windows. `args` are the arguments without the program name, `namen` the names of the own
/// environment. Returns the fault that ends the start; there is no other way out.
#[must_use]
pub fn lauf<I>(args: &[OsString], namen: I) -> Fehler
where
    I: IntoIterator<Item = OsString>,
{
    // step 0, before everything else
    if crate::tls_gesetzt(namen) {
        return Fehler::TlsUmgebung;
    }
    // step 1: the arguments
    let meldung = match crate::aufruf::aufruf_lesen(args) {
        Ok((meldung, _, _)) => meldung.is_some(),
        Err(f) => return f,
    };
    // fail closed: a Windows form that is there one day changes `luecke`, never this fallback
    luecke(System::Windows, meldung).unwrap_or(Fehler::Intern)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::lauf;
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

    #[test]
    fn with_the_report_step_1_ends_with_69() {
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

    #[test]
    fn without_the_report_step_2_ends_with_66() {
        let f = lauf(&os(&[START]), os(&["PATH"]));
        assert_eq!(f, Fehler::DateiModus);
        assert_eq!(f.exitcode(), 66);
        assert_eq!(
            f.zeile(),
            "lauf.datei_modus: Startdatei nicht eigen, nicht 0600 oder keine Datei\n"
        );
    }
}
