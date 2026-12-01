//! The order of "Lauf starten" under Windows against a stand-in of the system: every code of steps 0 to 3, the order of the
//! calls, "only standard error" without a connection and "exactly one line" with one.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{Cursor, Read};
use std::path::Path;
use std::rc::Rc;

use super::{Meldeweg, Oeffnen, WinSystem, lauf, startdatei_lesen};
use crate::fehler::Fehler;

const START: &str = r"C:\heim\beispiel\start.json";

/// The socket of the service. `aufruf_lesen` wants an absolute path, and what is absolute depends on the system of the build.
fn sockel() -> &'static str {
    if cfg!(windows) {
        r"C:\heim\beispiel\meldung.sock"
    } else {
        "/heim/beispiel/meldung.sock"
    }
}

fn os(w: &[&str]) -> Vec<OsString> {
    w.iter().map(OsString::from).collect()
}

/// What the stand-in saw, in order.
type Spur = Rc<RefCell<Vec<String>>>;

/// The start file of the stand-in: its text, or a file whose reading fails.
enum Datei {
    Text(Cursor<Vec<u8>>),
    Kaputt,
}

impl Read for Datei {
    fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Datei::Text(c) => c.read(puffer),
            Datei::Kaputt => Err(std::io::Error::other("kaputt")),
        }
    }
}

struct Klient {
    spur: Spur,
}

impl Meldeweg for Klient {
    fn schreiben(&mut self, zeile: &[u8]) {
        self.spur
            .borrow_mut()
            .push(format!("zeile {}", String::from_utf8_lossy(zeile)));
    }
}

/// The stand-in: with or without a listener at the socket, and what opening the start file gives.
struct Attrappe {
    hoerer: bool,
    datei: Result<Option<Vec<u8>>, Oeffnen>,
    spur: Spur,
}

impl Attrappe {
    /// A listener and an own start file with `text`.
    fn neu(text: &[u8]) -> Self {
        Attrappe {
            hoerer: true,
            datei: Ok(Some(text.to_vec())),
            spur: Spur::default(),
        }
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }
}

impl WinSystem for Attrappe {
    type Klient = Klient;
    type Datei = Datei;

    fn verbinden(&self, pfad: &Path) -> Option<Klient> {
        self.spur
            .borrow_mut()
            .push(format!("verbinden {}", pfad.display()));
        self.hoerer.then(|| Klient {
            spur: Rc::clone(&self.spur),
        })
    }

    fn startdatei_oeffnen(&self, pfad: &Path) -> Result<Datei, Oeffnen> {
        self.spur
            .borrow_mut()
            .push(format!("oeffnen {}", pfad.display()));
        match &self.datei {
            Ok(Some(t)) => Ok(Datei::Text(Cursor::new(t.clone()))),
            Ok(None) => Ok(Datei::Kaputt),
            Err(e) => Err(*e),
        }
    }
}

const ALLE: [Oeffnen; 7] = [
    Oeffnen::Fremd,
    Oeffnen::Offen,
    Oeffnen::Umgelenkt,
    Oeffnen::Art,
    Oeffnen::Form,
    Oeffnen::Fehlt,
    Oeffnen::Os,
];

#[test]
fn every_refusal_of_step_2_has_its_code() {
    for (e, f) in [
        (Oeffnen::Fremd, Fehler::DateiModus),
        (Oeffnen::Offen, Fehler::DateiModus),
        (Oeffnen::Umgelenkt, Fehler::DateiModus),
        (Oeffnen::Art, Fehler::DateiModus),
        (Oeffnen::Form, Fehler::DateiModus),
        (Oeffnen::Fehlt, Fehler::DateiUnlesbar),
        (Oeffnen::Os, Fehler::DateiUnlesbar),
    ] {
        assert_eq!(e.fehler(), f, "{e:?}");
        assert_eq!(e.fehler().exitcode(), 66, "{e:?}");
    }
    assert_eq!(
        Fehler::DateiModus.zeile(),
        "lauf.datei_modus: Startdatei nicht eigen, nicht 0600 oder keine Datei\n"
    );
    assert_eq!(
        Fehler::DateiUnlesbar.zeile(),
        "lauf.datei_unlesbar: Startdatei nicht lesbar\n"
    );
}

#[test]
fn step_0_ends_before_any_call() {
    let s = Attrappe::neu(b"{}");
    let f = lauf(
        &s,
        &os(&["--meldung", sockel(), START]),
        ["PATH", "SSL_CERT_FILE"],
    );
    assert_eq!(f, Fehler::TlsUmgebung);
    assert_eq!(f.zeile(), "lauf.tls_umgebung: TLS-Umgebung gesetzt\n");
    assert!(s.spur().is_empty(), "{:?}", s.spur());
}

#[test]
fn step_1_ends_with_a_wrong_call_before_any_call() {
    for schlecht in [
        &[][..],
        &[START, START][..],
        &["--meldung", r"heim\relativ.sock", START][..],
        &["--meldung", "heim/relativ.sock", START][..],
        &["--worker", START][..],
        &["--meldung", sockel()][..],
    ] {
        let s = Attrappe::neu(b"{}");
        let f = lauf(&s, &os(schlecht), ["PATH"]);
        assert_eq!(f, Fehler::Aufruf, "{schlecht:?}");
        assert_eq!(f.exitcode(), 64);
        assert!(s.spur().is_empty(), "{schlecht:?}: {:?}", s.spur());
    }
}

#[test]
fn the_report_without_a_listener_ends_with_69_on_standard_error_only() {
    for args in [
        &["--meldung", sockel(), START][..],
        &["--meldung", sockel(), "--worker", START][..],
    ] {
        let s = Attrappe {
            hoerer: false,
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(args), ["PATH"]);
        assert_eq!(f, Fehler::MeldungFehlt, "{args:?}");
        assert_eq!(f.exitcode(), 69);
        assert_eq!(
            f.zeile(),
            "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich\n"
        );
        // no line anywhere but standard error, and the start file is never opened
        assert_eq!(s.spur(), [format!("verbinden {}", sockel())], "{args:?}");
    }
}

#[test]
fn with_a_listener_a_refusal_of_step_2_writes_exactly_one_line() {
    for e in ALLE {
        let s = Attrappe {
            datei: Err(e),
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, e.fehler(), "{e:?}");
        let zeile = format!("zeile 66 {}\n", f.code());
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                zeile,
            ],
            "{e:?}"
        );
    }
}

#[test]
fn the_line_of_a_refusal_has_the_form_of_the_report() {
    let s = Attrappe {
        datei: Err(Oeffnen::Offen),
        ..Attrappe::neu(b"{}")
    };
    let _ = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    let spur = s.spur();
    let zeile = spur[2].strip_prefix("zeile ").unwrap_or_default();
    assert_eq!(zeile, "66 lauf.datei_modus\n");
    assert!(crate::meldezeile::zeile_gut(zeile.as_bytes()));
}

#[test]
fn without_the_report_step_2_refuses_without_a_line() {
    for e in ALLE {
        let s = Attrappe {
            datei: Err(e),
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(f, e.fehler(), "{e:?}");
        assert_eq!(s.spur(), [format!("oeffnen {START}")], "{e:?}");
    }
}

#[test]
fn a_file_that_cannot_be_read_is_unreadable() {
    for args in [&[START][..], &["--meldung", sockel(), START][..]] {
        let s = Attrappe {
            datei: Ok(None),
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(args), ["PATH"]);
        assert_eq!(f, Fehler::DateiUnlesbar, "{args:?}");
        let zeilen = s.spur().iter().filter(|z| z.starts_with("zeile ")).count();
        assert_eq!(zeilen, usize::from(args.len() > 1), "{args:?}");
    }
}

#[test]
fn after_step_2_the_start_ends_in_step_3_with_the_missing_configuration() {
    let s = Attrappe::neu(br#"{"schema": 1}"#);
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::KonfigFehlt);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(f.zeile(), "lauf.konfig_fehlt: Konfigurationsdatei fehlt\n");
    assert_eq!(s.spur(), [format!("oeffnen {START}")]);

    for args in [
        &["--meldung", sockel(), START][..],
        &["--meldung", sockel(), "--worker", START][..],
    ] {
        let s = Attrappe::neu(br#"{"schema": 1}"#);
        let f = lauf(&s, &os(args), ["PATH"]);
        assert_eq!(f, Fehler::KonfigFehlt, "{args:?}");
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                "zeile 78 lauf.konfig_fehlt\n".to_owned(),
            ],
            "{args:?}"
        );
    }
}

#[test]
fn step_2_reads_at_most_the_limit() {
    let max = usize::try_from(crate::START_LESEN_MAX).unwrap_or(usize::MAX);
    for (laenge, gelesen) in [
        (0, 0),
        (max - 1, max - 1),
        (max, max),
        (max + 1, max),
        (3 * max, max),
    ] {
        let s = Attrappe::neu(&vec![b'a'; laenge]);
        let text = startdatei_lesen(&s, Path::new(START));
        assert_eq!(text.map(|t| t.len()), Ok(gelesen), "{laenge}");
    }
    assert_eq!(crate::START_LESEN_MAX, 4097);
    let s = Attrappe::neu(b"{\"a\": 1}");
    assert_eq!(
        startdatei_lesen(&s, Path::new(START)),
        Ok(b"{\"a\": 1}".to_vec())
    );
}
