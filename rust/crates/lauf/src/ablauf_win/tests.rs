//! The order of "Lauf starten" under Windows against a stand-in of the system: every code of steps 0 to 3, the order of the
//! calls, "only standard error" without a connection and "exactly one line" with one.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{Cursor, Read};
use std::path::Path;
use std::rc::Rc;

use super::uebergabe::Ende;
use super::{Meldeweg, Oeffnen, WinSystem, startdatei_lesen};
use crate::fehler::Fehler;

/// The program of [`super::lauf`] for every case that ends with a fault before the starter.
fn lauf<I, N>(s: &Attrappe, args: &[OsString], namen: I) -> Fehler
where
    I: IntoIterator<Item = N>,
    N: AsRef<OsStr>,
{
    match super::lauf(s, args, namen) {
        Ende::Fehler(f) => f,
        Ende::Agent(code) => panic!("the case ends before the starter, not with {code}"),
    }
}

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

/// The stand-in: with or without a listener at the socket, what opening the start file gives, and the world of step 3.
/// Each switch of the world is a field of its own, so a case names the one it changes.
#[allow(clippy::struct_excessive_bools)]
struct Attrappe {
    hoerer: bool,
    datei: Result<Option<Vec<u8>>, Oeffnen>,
    spur: Spur,
    /// `%ProgramData%` of the system, `None`: the call fails.
    programmdaten: Option<String>,
    /// The text of the own SID, `None`: the call fails.
    sid: Option<String>,
    /// The check of the level `%ProgramData%\agent-workbench`.
    ebene: Result<(), Oeffnen>,
    /// The files kept by the administrators by their path; a path that is missing here is [`Oeffnen::Fehlt`].
    verwaltet: BTreeMap<String, Result<Option<Vec<u8>>, Oeffnen>>,
    /// The settings file by its path; `None`: it cannot be opened.
    einst: BTreeMap<String, Option<Vec<u8>>>,
    /// The clock of step 4b; `None`: it cannot be read.
    uhr: Option<i64>,
    /// The list of step 4b the source gives; `None`: there is none.
    liste: Option<modellwahl::Liste>,
    /// Step 5: the final path of the working folder with `\\?\`; `None`: it cannot be opened.
    endpfad: Option<String>,
    /// Step 5b: the state folder of the marks, made at the first call and removed with the stand-in.
    zustand: Zustand,
    /// Step 6a: the bytes of the enclosure file; `None`: it cannot be opened.
    einschluss: Option<Vec<u8>>,
    /// Step 6b: the data folders of the workbench.
    daten: Result<[String; 2], crate::datenordner::DatenordnerFehler>,
    /// Step 3: what opening the folder of the person gives.
    lauf_ordner: Result<(), Oeffnen>,
    /// The life of the folder of the person: opened, each file read from it, closed (apart from [`Attrappe::spur`], so the
    /// order of the other calls stays as it is).
    halt: Spur,
    /// Stage 11: the final path of a protected folder by its named path; a path missing here has itself as its final path,
    /// `None`: the folder cannot be opened.
    schutz: BTreeMap<String, Option<String>>,
    /// Before step 3: the session has no own target for the drive of the system.
    laufwerk_global: bool,
    /// The calls before step 3 for the drive and the places of stage 11 and 6b, each with the number of entries of
    /// [`Attrappe::spur`] at that moment (apart from it, so the order of the other calls stays as it is).
    orte: Spur,
    /// Step 4b: what the reader of the company default answers; a machine without the file by default.
    firmenvorgabe:
        Result<Option<regelebenen::vorgabe::Firmenvorgabe>, regelebenen::vorgabe::Vorgabefehler>,
    /// Step 4b: the paths the reader of the company default was asked for (apart from [`Attrappe::spur`], so the order of the
    /// other calls stays as it is).
    firma: Spur,
    /// Steps 6c and 6d: the calls of the control pipe and the profile, apart from [`Attrappe::spur`].
    steuer: Spur,
    /// Step 6c: whether the system knows the account of the platform service.
    dienst: bool,
    /// Steps 6d (the grants) to 8: the calls of the grants, the helpers, the places and the starter, apart from
    /// [`Attrappe::spur`].
    sitzung: Spur,
    /// Step 6d: whether the folder grants succeed. `false` by default, so a valid start of the cases of steps 2 to 6d ends at
    /// the grants with 69, as before they were built.
    freigaben: bool,
    /// Step 6d: whether the grant of window station and desktop succeeds.
    fenster: bool,
    /// Steps 7a and 7b: what starting a helper gives, by its program; a program missing here is [`super::hilfe::Ausfall::Fehlt`].
    hilfen: BTreeMap<String, Result<Vec<u8>, super::hilfe::Ausfall>>,
    /// Between steps 7a and 7b: the randomness of the system for the ticket of the run, `None`: the system gives none.
    schein: Option<[u8; crate::schein::ZUFALL_BYTES]>,
    /// Step 8: whether the places of the system can be read.
    plaetze: bool,
    /// Step 8: whether the process of the starter comes into being.
    starter: bool,
    /// Step 8: the exit code of the starter, `None`: it has none.
    code: Option<i32>,
    /// Step 8: whether the program of the search tool is there.
    such_mcp: bool,
    /// Step 8: whether an entry stands at `.opencode` in the folder of the container.
    heim_eintrag: bool,
    /// Step 8: the checks of the program of the search tool and of the home, apart from [`Attrappe::sitzung`].
    pruefungen: Spur,
}

/// The open folder of the person of the stand-in: it writes its close into [`Attrappe::halt`].
#[derive(Debug)]
struct Halt(Spur);

impl Drop for Halt {
    fn drop(&mut self) {
        self.0.borrow_mut().push("ordner zu".to_owned());
    }
}

/// The folder of the person of the test.
const ORDNER: &str = r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-11-22-33-1001";

impl Attrappe {
    /// A listener, an own start file with `text`, and a valid world of step 3.
    fn neu(text: &[u8]) -> Self {
        Attrappe {
            hoerer: true,
            datei: Ok(Some(text.to_vec())),
            spur: Spur::default(),
            programmdaten: Some(PROGRAMMDATEN.to_owned()),
            sid: Some(SID.to_owned()),
            ebene: Ok(()),
            verwaltet: BTreeMap::from([
                (KONFIG.to_owned(), Ok(Some(konfig_text().into_bytes()))),
                (VORGABE.to_owned(), Ok(Some(EINST.as_bytes().to_vec()))),
            ]),
            einst: BTreeMap::from([(EINST_PFAD.to_owned(), Some(EINST.as_bytes().to_vec()))]),
            uhr: Some(UHR),
            liste: None,
            endpfad: Some(format!(r"\\?\{ARBEIT}")),
            zustand: Zustand::neu(),
            einschluss: Some(einschluss_text(&[ARBEIT_WURZEL])),
            daten: Ok([DATEN_LOKAL.to_owned(), DATEN_PROGRAMM.to_owned()]),
            lauf_ordner: Ok(()),
            halt: Spur::default(),
            schutz: BTreeMap::new(),
            laufwerk_global: true,
            orte: Spur::default(),
            firmenvorgabe: Err(regelebenen::vorgabe::Vorgabefehler::DateiUnsicher),
            firma: Spur::default(),
            steuer: Spur::default(),
            dienst: true,
            sitzung: Spur::default(),
            freigaben: false,
            fenster: true,
            hilfen: BTreeMap::from([
                (RANGKERN.to_owned(), Ok(br#"{"bereit":true}"#.to_vec())),
                (
                    MODELLWEG.to_owned(),
                    Ok(br#"{"bereit":true,"port":40001}"#.to_vec()),
                ),
            ]),
            schein: Some(ZUFALL),
            plaetze: true,
            starter: true,
            code: Some(0),
            such_mcp: true,
            heim_eintrag: false,
            pruefungen: Spur::default(),
        }
    }

    /// The world of a start that reaches the starter: the grants succeed.
    fn bis_zum_starter(text: &[u8]) -> Self {
        Attrappe {
            freigaben: true,
            ..Attrappe::neu(text)
        }
    }

    fn sitzung(&self) -> Vec<String> {
        self.sitzung.borrow().clone()
    }

    /// Whether the folder of the person of step 3 is closed already.
    fn ordner_zu(&self) -> bool {
        self.halt.borrow().last().map(String::as_str) == Some("ordner zu")
    }

    fn halt(&self) -> Vec<String> {
        self.halt.borrow().clone()
    }

    fn orte(&self) -> Vec<String> {
        self.orte.borrow().clone()
    }

    /// Writes the call `was` into [`Attrappe::orte`], after the number of entries of [`Attrappe::spur`] so far.
    fn ort_ruf(&self, was: &str) {
        let n = self.spur.borrow().len();
        self.orte.borrow_mut().push(format!("{n} {was}"));
    }

    /// Writes into [`Attrappe::halt`] that the file `pfad` is opened, when it lies in the folder of the person.
    fn gelesen(&self, pfad: &str) {
        if let Some(name) = pfad.strip_prefix(&format!("{ORDNER}\\")) {
            self.halt.borrow_mut().push(format!("lesen {name}"));
        }
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }
}

impl WinSystem for Attrappe {
    type Klient = Klient;
    type Datei = Datei;
    type LaufOrdner = Halt;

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

    fn programmdaten(&self) -> Option<String> {
        self.programmdaten.clone()
    }

    fn eigene_sid(&self) -> Option<String> {
        self.sid.clone()
    }

    fn systemlaufwerk_global(&self) -> bool {
        self.ort_ruf("laufwerk");
        self.laufwerk_global
    }

    fn ebene_oeffnen(&self, pfad: &Path) -> Result<(), Oeffnen> {
        self.spur
            .borrow_mut()
            .push(format!("ebene {}", pfad.display()));
        self.ebene
    }

    fn verwaltet_oeffnen(&self, pfad: &Path, leser: &str) -> Result<Datei, Oeffnen> {
        self.spur
            .borrow_mut()
            .push(format!("verwaltet {} {leser}", pfad.display()));
        self.gelesen(&pfad.display().to_string());
        match self.verwaltet.get(&pfad.display().to_string()) {
            None => Err(Oeffnen::Fehlt),
            Some(Ok(Some(t))) => Ok(Datei::Text(Cursor::new(t.clone()))),
            Some(Ok(None)) => Ok(Datei::Kaputt),
            Some(Err(e)) => Err(*e),
        }
    }

    fn lauf_ordner_oeffnen(&self, pfad: &Path, leser: &str) -> Result<Halt, Oeffnen> {
        self.halt
            .borrow_mut()
            .push(format!("ordner auf {} {leser}", pfad.display()));
        self.lauf_ordner.map(|()| Halt(Rc::clone(&self.halt)))
    }

    fn einstellungen_oeffnen(&self, pfad: &Path) -> Option<Datei> {
        self.spur
            .borrow_mut()
            .push(format!("einst {}", pfad.display()));
        self.einst
            .get(&pfad.display().to_string())?
            .as_ref()
            .map(|t| Datei::Text(Cursor::new(t.clone())))
    }

    fn firmenvorgabe(
        &self,
        pfad: &str,
    ) -> Result<Option<regelebenen::vorgabe::Firmenvorgabe>, regelebenen::vorgabe::Vorgabefehler>
    {
        self.firma.borrow_mut().push(pfad.to_owned());
        self.firmenvorgabe.clone()
    }

    fn jetzt_ms(&self) -> Option<i64> {
        self.spur.borrow_mut().push("uhr".to_owned());
        self.uhr
    }

    fn modellliste(
        &self,
        harness: &str,
        route: &einstellungen::Route,
        schluessel: Option<&Path>,
        jetzt_ms: i64,
    ) -> Option<modellwahl::Liste> {
        let schluessel = schluessel.map_or_else(|| "-".to_owned(), |p| p.display().to_string());
        self.spur.borrow_mut().push(format!(
            "liste {harness} {} {schluessel} {jetzt_ms}",
            route.schluessel()
        ));
        self.liste.clone()
    }
}

const ALLE: [Oeffnen; 8] = [
    Oeffnen::Fremd,
    Oeffnen::Offen,
    Oeffnen::Umgelenkt,
    Oeffnen::Art,
    Oeffnen::Form,
    Oeffnen::Fehlt,
    Oeffnen::Volume,
    Oeffnen::Os,
];

/// The code of a refusal `e` below the level: missing `fehlt`, another volume 78 `lauf.ort_fremd`, otherwise `sonst`.
fn unter_ebene(e: Oeffnen, fehlt: Fehler, sonst: Fehler) -> Fehler {
    match e {
        Oeffnen::Fehlt => fehlt,
        Oeffnen::Volume => Fehler::OrtFremd,
        _ => sonst,
    }
}

#[test]
fn every_refusal_of_step_2_has_its_code() {
    for (e, f) in [
        (Oeffnen::Fremd, Fehler::DateiModus),
        (Oeffnen::Offen, Fehler::DateiModus),
        (Oeffnen::Umgelenkt, Fehler::DateiModus),
        (Oeffnen::Art, Fehler::DateiModus),
        (Oeffnen::Form, Fehler::DateiModus),
        (Oeffnen::Volume, Fehler::DateiModus),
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

// ---- Step 3: the own configuration, the settings file and the default of the firm --------------------------------------

const PROGRAMMDATEN: &str = r"C:\ProgramData";
const SID: &str = "S-1-5-21-11-22-33-1001";
const EBENE: &str = r"C:\ProgramData\agent-workbench";
const KONFIG: &str = r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-11-22-33-1001\lauf.json";
const VORGABE: &str = r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-11-22-33-1001\vorgabe.json";
const EINST_PFAD: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\einstellungen.json";

/// Valid settings of contract 2 (the text of the Unix tests of the order, `ablauf/tests.rs`).
const EINST: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{"host":"api.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":true,"pfade":[{"methode":"GET","pfad":"/copilot_internal/*"}]},{"host":"telemetry.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{"methode":"POST","pfad":"/telemetry"}]}]},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

/// A valid own configuration under Windows whose settings file is [`EINST_PFAD`].
fn konfig_text() -> String {
    let w = r"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench";
    let p = r"C:\\Programme\\Werkbank";
    format!(
        concat!(
            r#"{{"fassung":1,"einstellungen":"{w}\\einstellungen.json","vault":"C:\\heim\\beispiel\\vault","#,
            r#""protokoll":"{w}\\protokoll","zustand":"{w}\\zustand","laufzeit":"{w}\\laufzeit","sitzungen":"{w}\\sitzungen","#,
            r#""gespraeche":"{w}\\gespraeche","heim":"C:\\heim\\beispiel","path":"C:\\Windows\\System32","#,
            r#""programme":{{"rangkern":"{p}\\rangkern.exe","modellweg":"{p}\\modellweg.exe","kind":"{p}\\kind.exe","#,
            r#""such_mcp":"{p}\\such-mcp.exe","weiter":"{p}\\weiter.exe"}},"#,
            r#""harness":{{"pi":"{p}\\pi\\cli.js","opencode":"{p}\\opencode.exe"}},"#,
            r#""programmordner":["{p}"],"schluessel":{{"lokal-beispiel":"{w}\\k\\lokal"}},"ca_zulassung":"offen"}}"#
        ),
        w = w,
        p = p
    )
}

fn einst_spur() -> String {
    format!("einst {EINST_PFAD}")
}

fn konfig_spur() -> String {
    format!("verwaltet {KONFIG} {SID}")
}

fn ebene_spur() -> String {
    format!("ebene {EBENE}")
}

/// The level is a junction (`Umgelenkt`), has another owner such as the person (`Fremd`), an open list (`Offen`), is no folder
/// (`Art`) or an error of the system: 78 `lauf.konfig_kaputt`, and no file below it is opened; a missing level is 78
/// `lauf.konfig_fehlt`; a level on another volume than the folder of Windows is 78 `lauf.ort_fremd`.
#[test]
fn every_refusal_of_the_level_ends_with_78_before_the_configuration() {
    for e in ALLE {
        let mut s = Attrappe::neu(b"{}");
        s.ebene = Err(e);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        let erwartet = unter_ebene(e, Fehler::KonfigFehlt, Fehler::KonfigKaputt);
        assert_eq!(f, erwartet, "{e:?}");
        assert_eq!(f.exitcode(), 78, "{e:?}");
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                ebene_spur(),
                format!("zeile 78 {}\n", f.code()),
            ],
            "{e:?}"
        );
    }
    // counter-check: the level passes, the configuration is read next
    let s = Attrappe::neu(b"{}");
    let ort = super::ort(&s).expect("place");
    assert_eq!(ort.ebene, EBENE);
    assert!(super::konfig_lesen(&s, &ort).is_ok());
    assert_eq!(s.spur(), [ebene_spur(), konfig_spur()]);
}

#[test]
fn the_configuration_of_the_test_reads_under_the_windows_rule() {
    let k = crate::konfig_form::lesen_text_windows(konfig_text().as_bytes()).expect("valid");
    assert_eq!(k.einstellungen, Path::new(EINST_PFAD));
    assert_eq!(
        crate::konfig_form::ordner_windows(PROGRAMMDATEN, SID)
            .map(|o| crate::konfig_form::datei_windows(&o, "lauf.json")),
        Some(Path::new(KONFIG).to_path_buf())
    );
}

#[test]
fn after_step_3_a_broken_start_file_ends_in_step_4_with_65() {
    let s = Attrappe::neu(br#"{"schema": 1}"#);
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert!(matches!(f, Fehler::Start(_)), "{f:?}");
    assert_eq!(f.exitcode(), 65);
    // the configuration before the settings, the settings from the path in it; the default comes after step 4
    assert_eq!(
        s.spur(),
        [
            format!("oeffnen {START}"),
            ebene_spur(),
            konfig_spur(),
            einst_spur()
        ]
    );

    for args in [
        &["--meldung", sockel(), START][..],
        &["--meldung", sockel(), "--worker", START][..],
    ] {
        let s = Attrappe::neu(br#"{"schema": 1}"#);
        let f = lauf(&s, &os(args), ["PATH"]);
        assert_eq!(f.exitcode(), 65, "{args:?}");
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                ebene_spur(),
                konfig_spur(),
                einst_spur(),
                format!("zeile 65 {}\n", f.code()),
            ],
            "{args:?}"
        );
    }
}

/// Without a place (`%ProgramData%` or the SID not known, a folder without the form of a Windows path) step 3 ends with its own
/// code 78 `lauf.ort_fremd` (decision of the orchestrator, 02.12.2026; alt: 78 `lauf.konfig_fehlt`), before any folder is opened.
#[test]
fn without_a_place_step_3_ends_with_the_foreign_place() {
    let ohne_daten = Attrappe {
        programmdaten: None,
        ..Attrappe::neu(b"{}")
    };
    let ohne_sid = Attrappe {
        sid: None,
        ..Attrappe::neu(b"{}")
    };
    let schlechte_sid = Attrappe {
        sid: Some(r"S-1-5\..".to_owned()),
        ..Attrappe::neu(b"{}")
    };
    let unc = Attrappe {
        programmdaten: Some(r"\\server\daten".to_owned()),
        ..Attrappe::neu(b"{}")
    };
    for s in [ohne_daten, ohne_sid, schlechte_sid, unc] {
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::OrtFremd);
        assert_eq!(f.exitcode(), 78);
        assert_eq!(
            f.zeile(),
            "lauf.ort_fremd: Ort der Konfiguration unbekannt oder nicht auf dem Laufwerk von Windows\n"
        );
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                "zeile 78 lauf.ort_fremd\n".to_owned(),
            ]
        );
        assert_eq!(s.halt(), [] as [String; 0]);
    }
}

#[test]
fn a_missing_configuration_ends_with_78_konfig_fehlt() {
    let mut s = Attrappe::neu(b"{}");
    s.verwaltet.remove(KONFIG);
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::KonfigFehlt);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(f.zeile(), "lauf.konfig_fehlt: Konfigurationsdatei fehlt\n");
    assert_eq!(
        s.spur(),
        [format!("oeffnen {START}"), ebene_spur(), konfig_spur()]
    );
}

/// Owner the person (`Fremd`), a right of the person to write or an unknown entry (`Offen`), a junction (`Umgelenkt`), a folder
/// (`Art`), an error of the system: each is 78 `lauf.konfig_kaputt`, and the settings file is never opened; a file on another
/// volume than the folder of Windows is 78 `lauf.ort_fremd`.
#[test]
fn every_refusal_of_the_configuration_ends_with_78_konfig_kaputt() {
    for e in ALLE {
        let mut s = Attrappe::neu(b"{}");
        s.verwaltet.insert(KONFIG.to_owned(), Err(e));
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        let erwartet = unter_ebene(e, Fehler::KonfigFehlt, Fehler::KonfigKaputt);
        assert_eq!(f, erwartet, "{e:?}");
        assert_eq!(f.exitcode(), 78, "{e:?}");
        assert_eq!(
            s.spur(),
            [
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}"),
                ebene_spur(),
                konfig_spur(),
                format!("zeile 78 {}\n", f.code()),
            ],
            "{e:?}"
        );
    }
    assert_eq!(
        Fehler::KonfigKaputt.zeile(),
        "lauf.konfig_kaputt: Konfigurationsdatei nicht lesbar oder ungueltig\n"
    );
}

#[test]
fn a_configuration_that_cannot_be_read_or_is_too_long_or_broken_is_kaputt() {
    let max = usize::try_from(crate::konfig_form::KONFIG_MAX).unwrap_or(usize::MAX);
    let mut lang = konfig_text().into_bytes();
    lang.resize(max + 1, b' ');
    for inhalt in [
        None,
        Some(lang),
        Some(b"{}".to_vec()),
        Some(
            konfig_text()
                .replacen(
                    "\"heim\":\"C:\\\\heim\\\\beispiel\"",
                    "\"heim\":\"/heim/beispiel\"",
                    1,
                )
                .into_bytes(),
        ),
        Some(
            konfig_text()
                .replacen("{\"fassung\":1,", "{\"fassung\":1,\"neu\":1,", 1)
                .into_bytes(),
        ),
        Some(
            konfig_text()
                .replacen("\"ca_zulassung\":\"offen\"", "\"ca_zulassung\":\"ja\"", 1)
                .into_bytes(),
        ),
    ] {
        let mut s = Attrappe::neu(b"{}");
        if let Some(t) = &inhalt {
            assert_ne!(t, konfig_text().as_bytes());
        }
        s.verwaltet.insert(KONFIG.to_owned(), Ok(inhalt.clone()));
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(f, Fehler::KonfigKaputt, "{:?}", inhalt.map(|t| t.len()));
        assert_eq!(
            s.spur(),
            [format!("oeffnen {START}"), ebene_spur(), konfig_spur()]
        );
    }
}

#[test]
fn every_missing_key_of_the_configuration_is_kaputt() {
    for k in [
        "fassung",
        "einstellungen",
        "vault",
        "protokoll",
        "zustand",
        "laufzeit",
        "sitzungen",
        "gespraeche",
        "heim",
        "path",
        "programme",
        "harness",
        "programmordner",
        "schluessel",
        "ca_zulassung",
    ] {
        let alt = format!("\"{k}\":");
        let t = konfig_text().replacen(&alt, "\"anders\":", 1);
        assert_ne!(t, konfig_text(), "{k}");
        let mut s = Attrappe::neu(b"{}");
        s.verwaltet
            .insert(KONFIG.to_owned(), Ok(Some(t.into_bytes())));
        assert_eq!(
            lauf(&s, &os(&[START]), ["PATH"]),
            Fehler::KonfigKaputt,
            "{k}"
        );
    }
}

#[test]
fn the_settings_file_ends_with_its_codes() {
    // it cannot be opened, cannot be read, breaks contract 2
    let mut nicht_da = Attrappe::neu(b"{}");
    nicht_da.einst.clear();
    let f = lauf(&nicht_da, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinstUnlesbar);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(
        nicht_da.spur(),
        [
            format!("oeffnen {START}"),
            ebene_spur(),
            konfig_spur(),
            einst_spur()
        ]
    );

    let mut zu = Attrappe::neu(b"{}");
    zu.einst.insert(EINST_PFAD.to_owned(), None);
    assert_eq!(lauf(&zu, &os(&[START]), ["PATH"]), Fehler::EinstUnlesbar);

    let mut kaputt = Attrappe::neu(b"{}");
    kaputt
        .einst
        .insert(EINST_PFAD.to_owned(), Some(b"{\"fassung\":2}".to_vec()));
    let f = lauf(&kaputt, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert!(matches!(f, Fehler::Einst(_)), "{f:?}");
    assert!(f.code().starts_with("einst."), "{}", f.code());
    assert_eq!(f.exitcode(), 78);
    assert_eq!(
        kaputt.spur().last().cloned(),
        Some(format!("zeile 78 {}\n", f.code()))
    );
    // the same text gives the same code as the reader of the Unix form
    assert_eq!(
        crate::konfig_form::einstellungen_aus(Cursor::new(b"{\"fassung\":2}".to_vec())).err(),
        Some(f)
    );
}

#[test]
fn the_default_of_the_firm_is_read_from_the_same_folder() {
    let s = Attrappe::neu(b"{}");
    let ort = super::ort(&s).expect("place");
    assert_eq!(ort.sid, SID);
    assert_eq!(ort.vorgabe(), Path::new(VORGABE));
    assert!(super::vorgabe_lesen(&s, &ort).is_ok());
    assert_eq!(s.spur(), [format!("verwaltet {VORGABE} {SID}")]);

    let mut fehlt = Attrappe::neu(b"{}");
    fehlt.verwaltet.remove(VORGABE);
    assert_eq!(
        super::vorgabe_lesen(&fehlt, &ort).err(),
        Some(Fehler::VorgabeFehlt)
    );
    for e in ALLE {
        let mut s = Attrappe::neu(b"{}");
        s.verwaltet.insert(VORGABE.to_owned(), Err(e));
        let erwartet = unter_ebene(e, Fehler::VorgabeFehlt, Fehler::VorgabeUnsicher);
        let f = super::vorgabe_lesen(&s, &ort).err();
        assert_eq!(f, Some(erwartet), "{e:?}");
        assert_eq!(f.map(|f| f.exitcode()), Some(78), "{e:?}");
    }
    let max = usize::try_from(crate::konfig_form::VORGABE_MAX).unwrap_or(usize::MAX);
    let mut lang = EINST.as_bytes().to_vec();
    lang.resize(max + 1, b' ');
    for (inhalt, erwartet) in [
        (None, Fehler::VorgabeUnsicher),
        (Some(lang), Fehler::VorgabeUnsicher),
        (Some(b"{\"fassung\":2}".to_vec()), Fehler::VorgabeKaputt),
    ] {
        let mut s = Attrappe::neu(b"{}");
        s.verwaltet.insert(VORGABE.to_owned(), Ok(inhalt));
        assert_eq!(super::vorgabe_lesen(&s, &ort).err(), Some(erwartet));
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

// ---- Steps 4, the lock of auto, 4a and 4b ------------------------------------------------------------------------------------

/// The clock of the stand-in (1 December 2026).
const UHR: i64 = 1_796_083_200_000;
/// The key file of the route `lokal-beispiel` in [`konfig_text`].
const SCHLUESSEL: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\k\lokal";
const QWEN: &str = r#"{"modell":"qwen3:8b","verfuegbar":"ja","grund":null,"efforts":["off"]}"#;
const QWEN_DENKT: &str = r#"{"modell":"qwen3:8b","verfuegbar":"ja","grund":null,"efforts":["off","minimal","low","medium","high"]}"#;
const SONNET: &str =
    r#"{"modell":"claude-sonnet-5.5","verfuegbar":"ja","grund":null,"efforts":["none","low"]}"#;
const ANDERES: &str =
    r#"{"modell":"gpt-6-luna","verfuegbar":"ja","grund":null,"efforts":["none","low"]}"#;

/// The customer of a start in these tests: `k-beispiel` on a local route, none on a cloud route. Stage 16a of contract 1
/// blocks a cloud start with a customer while no entry in `modellklassen` exists (decision A of the orchestrator,
/// 04.12.2026); these tests check the steps after it, not the customer.
fn kunde_der_route(route: &str) -> &'static str {
    if route.starts_with("cloud") {
        "null"
    } else {
        "\"k-beispiel\""
    }
}

/// A start file with a Windows path as `arbeitsordner`.
fn start_win(harness: &str, modell: &str, route: &str) -> Vec<u8> {
    let kunde = kunde_der_route(route);
    format!(
        r#"{{"fassung":1,"sitzung":"s-1","harness":"{harness}","modell":"{modell}","route":"{route}","kunde":{kunde},"arbeitsordner":"C:\\heim\\beispiel\\arbeit"}}"#
    )
    .into_bytes()
}

fn pi() -> Vec<u8> {
    start_win("pi", "qwen3:8b", "lokal-beispiel")
}

fn copilot() -> Vec<u8> {
    start_win("copilot", "claude-sonnet-5.5", "cloud-beispiel")
}

/// A measured list of `harness`, measured a second before [`UHR`].
fn liste(harness: &str, modelle: &str) -> modellwahl::Liste {
    let (anbieter, quelle) = if harness == "copilot" {
        ("copilot", "halter-get-models")
    } else {
        ("wb-lokal", "lokal-api-tags")
    };
    let zeit = UHR - 1000;
    modellwahl::lesen(
        format!(
            r#"{{"fassung":1,"harness":"{harness}","anbieter":"{anbieter}","quelle":"{quelle}","stand":"gemessen","grund":null,"gemessen_ms":{zeit},"verworfen":0,"abgeschnitten":false,"modelle":[{modelle}]}}"#
        )
        .as_bytes(),
    )
    .expect("list")
}

/// The calls of steps 2 and 3 without a report.
fn bis_3() -> Vec<String> {
    vec![
        format!("oeffnen {START}"),
        ebene_spur(),
        konfig_spur(),
        einst_spur(),
    ]
}

fn vorgabe_spur() -> String {
    format!("verwaltet {VORGABE} {SID}")
}

fn mit(mut spur: Vec<String>, weiter: &[String]) -> Vec<String> {
    spur.extend_from_slice(weiter);
    spur
}

/// The call of a worker: `--worker` stands only right after the path of the report (contract 1, step 1).
fn worker() -> Vec<OsString> {
    os(&["--meldung", sockel(), "--worker", START])
}

/// The calls of the stand-in without the connection and the line of the report.
fn ohne_meldung(spur: Vec<String>) -> Vec<String> {
    spur.into_iter()
        .filter(|z| !z.starts_with("verbinden ") && !z.starts_with("zeile "))
        .collect()
}

#[test]
fn without_worker_a_valid_start_passes_steps_4_to_4b_and_reads_no_list() {
    for text in [pi(), copilot()] {
        // a list is there, but without --worker it is never asked for, nor the clock
        let s = Attrappe {
            liste: Some(liste("pi", QWEN)),
            ..Attrappe::neu(&text)
        };
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(f, Fehler::EinschlussFehlt);
        assert_eq!(f.exitcode(), 69);
        assert_eq!(
            f.zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n"
        );
        assert_eq!(
            s.spur(),
            mit(mit(bis_3(), &[vorgabe_spur()]), &kette_spur())
        );

        let s = Attrappe::neu(&text);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::EinschlussFehlt);
        let mut soll = vec![format!("verbinden {}", sockel())];
        soll.extend(bis_3());
        soll.push(vorgabe_spur());
        soll.extend(kette_spur());
        soll.push("zeile 69 lauf.einschluss_fehlt\n".to_owned());
        assert_eq!(s.spur(), soll);
    }
}

#[test]
fn step_4_refuses_a_posix_working_folder_with_65() {
    let text = String::from_utf8(pi())
        .expect("text")
        .replacen(r"C:\\heim\\beispiel\\arbeit", "/heim/beispiel/arbeit", 1)
        .into_bytes();
    assert_ne!(text, pi());
    // the counter probe: the same start file passes the POSIX rule, so only the rule of Windows refuses it
    assert!(start::lesen_datei_nach(&text, start::Pfadform::Posix).is_ok());
    assert!(start::lesen_datei_nach(&pi(), start::Pfadform::Posix).is_err());
    for args in [os(&[START]), worker()] {
        let s = Attrappe {
            liste: Some(liste("pi", QWEN)),
            ..Attrappe::neu(&text)
        };
        let f = lauf(&s, &args, ["PATH"]);
        assert_eq!(f, Fehler::Start(start::Fehler::OrdnerUngueltig), "{args:?}");
        assert_eq!(f.exitcode(), 65);
        assert_eq!(f.code(), "start.ordner_ungueltig");
        assert_eq!(ohne_meldung(s.spur()), bis_3(), "{args:?}");
    }
}

#[test]
fn step_4_checks_the_start_against_the_settings() {
    // a customer the settings do not know: 65, before the default
    let text = String::from_utf8(pi())
        .expect("text")
        .replacen("k-beispiel", "k-fremd", 1)
        .into_bytes();
    let s = Attrappe::neu(&text);
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f.exitcode(), 65, "{f:?}");
    assert!(f.code().starts_with("start."), "{}", f.code());
    assert_eq!(s.spur(), bis_3());
}

#[test]
fn the_lock_of_auto_ends_with_69_before_the_default_and_the_list() {
    for (modell, soll) in [
        ("auto", Fehler::ModellAuto),
        ("gpt-5.6-luna-free-auto", Fehler::ModellAuto),
        ("Auto", Fehler::ModellAuto),
        ("autopilot", Fehler::EinschlussFehlt),
    ] {
        let s = Attrappe::neu(&start_win("copilot", modell, "cloud-beispiel"));
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(f, soll, "{modell}");
        assert_eq!(f.exitcode(), 69, "{modell}");
        if soll == Fehler::ModellAuto {
            assert_eq!(f.code(), "lauf.modell_auto");
            assert_eq!(
                s.spur(),
                bis_3(),
                "{modell}: the default is read only after the lock"
            );
        }
        // with --worker the lock comes before the clock and the list as well
        let s = Attrappe {
            liste: Some(liste("copilot", SONNET)),
            ..Attrappe::neu(&start_win("copilot", modell, "cloud-beispiel"))
        };
        let f = lauf(&s, &worker(), ["PATH"]);
        if soll == Fehler::ModellAuto {
            assert_eq!(f, Fehler::ModellAuto, "{modell}");
            assert_eq!(ohne_meldung(s.spur()), bis_3(), "{modell}");
            assert_eq!(
                s.spur().last().cloned(),
                Some("zeile 69 lauf.modell_auto\n".to_owned())
            );
        }
    }
}

#[test]
fn step_4a_ends_a_local_route_without_a_target_with_78() {
    // settings of version 1: the local route has no target
    let f1 = r#"{"fassung":1,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern"},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten"}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;
    for args in [os(&[START]), worker()] {
        let mut s = Attrappe {
            liste: Some(liste("pi", QWEN)),
            ..Attrappe::neu(&pi())
        };
        s.einst
            .insert(EINST_PFAD.to_owned(), Some(f1.as_bytes().to_vec()));
        let f = lauf(&s, &args, ["PATH"]);
        assert_eq!(f, Fehler::ZielFehlt, "{args:?}");
        assert_eq!(f.exitcode(), 78);
        assert_eq!(f.code(), "lauf.ziel_fehlt");
        // before the default and before the list
        assert_eq!(ohne_meldung(s.spur()), bis_3(), "{args:?}");
    }
    // a cloud route has no step 4a
    let mut s = Attrappe::neu(&copilot());
    s.einst
        .insert(EINST_PFAD.to_owned(), Some(f1.as_bytes().to_vec()));
    s.verwaltet
        .insert(VORGABE.to_owned(), Ok(Some(f1.as_bytes().to_vec())));
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
}

#[test]
fn step_4a_reads_the_default_of_the_firm_with_its_codes() {
    // missing, unsafe, broken: the reader of step 3 (`vorgabe_lesen`), now in the order
    let mut fehlt = Attrappe::neu(&pi());
    fehlt.verwaltet.remove(VORGABE);
    let f = lauf(&fehlt, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::VorgabeFehlt);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(ohne_meldung(fehlt.spur()), mit(bis_3(), &[vorgabe_spur()]));
    for e in ALLE {
        let mut s = Attrappe::neu(&pi());
        s.verwaltet.insert(VORGABE.to_owned(), Err(e));
        let soll = unter_ebene(e, Fehler::VorgabeFehlt, Fehler::VorgabeUnsicher);
        assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), soll, "{e:?}");
    }
    // the intersection rule: a route of the user the default lacks (the route and its customer under another key, so the
    // default stays valid)
    let ohne_lokal = EINST.replace(r#""lokal-beispiel""#, r#""lokal-anders""#);
    assert_ne!(ohne_lokal, EINST);
    let mut fremd = Attrappe {
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    fremd
        .verwaltet
        .insert(VORGABE.to_owned(), Ok(Some(ohne_lokal.into_bytes())));
    let f = lauf(
        &fremd,
        &os(&["--meldung", sockel(), "--worker", START]),
        ["PATH"],
    );
    assert_eq!(f, Fehler::VorgabeRouteFremd);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(
        fremd.spur().last().cloned(),
        Some(format!("zeile 78 {}\n", f.code()))
    );
    assert!(
        !fremd
            .spur()
            .iter()
            .any(|z| z == "uhr" || z.starts_with("liste "))
    );
    // the same rule as under Unix: a default whose route fixes a model with auto is broken as a whole
    let mit_auto = EINST.replacen(r#""modell":"qwen3:8b""#, r#""modell":"auto""#, 1);
    let mut auto = Attrappe::neu(&copilot());
    auto.verwaltet
        .insert(VORGABE.to_owned(), Ok(Some(mit_auto.into_bytes())));
    assert_eq!(lauf(&auto, &os(&[START]), ["PATH"]), Fehler::VorgabeKaputt);
}

#[test]
fn step_4b_with_worker_and_a_waehlbar_model_goes_on() {
    let s = Attrappe {
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    // the clock after the default, then the list of the route with its key file, then steps 5 to 6b
    assert_eq!(
        ohne_meldung(s.spur()),
        mit(
            mit(
                bis_3(),
                &[
                    vorgabe_spur(),
                    "uhr".to_owned(),
                    format!("liste pi lokal-beispiel {SCHLUESSEL} {UHR}"),
                ]
            ),
            &kette_spur()
        )
    );

    let s = Attrappe {
        liste: Some(liste("copilot", SONNET)),
        ..Attrappe::neu(&copilot())
    };
    let f = lauf(
        &s,
        &os(&["--meldung", sockel(), "--worker", START]),
        ["PATH"],
    );
    assert_eq!(f, Fehler::EinschlussFehlt);
    let spur = s.spur();
    assert!(
        spur.contains(&format!("liste copilot cloud-beispiel - {UHR}")),
        "{spur:?}"
    );
    assert_eq!(
        spur.last().cloned(),
        Some("zeile 69 lauf.einschluss_fehlt\n".to_owned())
    );
}

#[test]
fn step_4b_without_a_list_ends_with_69_modellwahl_nicht_geprueft() {
    for (text, harness, route) in [
        (copilot(), "copilot", "cloud-beispiel"),
        (pi(), "pi", "lokal-beispiel"),
    ] {
        let s = Attrappe::neu(&text);
        let f = lauf(
            &s,
            &os(&["--meldung", sockel(), "--worker", START]),
            ["PATH"],
        );
        assert_eq!(f, Fehler::ModellwahlNichtGeprueft, "{harness}");
        assert_eq!(f.exitcode(), 69);
        assert_eq!(f.code(), "lauf.modellwahl_nicht_geprueft");
        let schluessel = if harness == "pi" { SCHLUESSEL } else { "-" };
        let mut soll = vec![format!("verbinden {}", sockel())];
        soll.extend(bis_3());
        soll.extend([
            vorgabe_spur(),
            "uhr".to_owned(),
            format!("liste {harness} {route} {schluessel} {UHR}"),
            "zeile 69 lauf.modellwahl_nicht_geprueft\n".to_owned(),
        ]);
        assert_eq!(s.spur(), soll, "{harness}");
    }
}

#[test]
fn step_4b_without_a_clock_checks_nothing_and_reads_no_list() {
    let s = Attrappe {
        uhr: None,
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::ModellwahlNichtGeprueft);
    assert_eq!(
        ohne_meldung(s.spur()),
        mit(bis_3(), &[vorgabe_spur(), "uhr".to_owned()])
    );
}

#[test]
fn step_4b_refuses_a_model_that_is_not_waehlbar() {
    // the list names only another model, or the model as not available
    for modelle in [
        ANDERES,
        &SONNET.replacen(
            r#""verfuegbar":"ja","grund":null"#,
            r#""verfuegbar":"nein","grund":"picker_aus""#,
            1,
        ),
    ] {
        let s = Attrappe {
            liste: Some(liste("copilot", modelle)),
            ..Attrappe::neu(&copilot())
        };
        let f = lauf(&s, &worker(), ["PATH"]);
        assert_eq!(f, Fehler::ModellNichtWaehlbar, "{modelle}");
        assert_eq!(f.exitcode(), 69);
    }
    // a list that is too old is not checked
    let mut alt = Attrappe {
        liste: Some(liste("copilot", SONNET)),
        ..Attrappe::neu(&copilot())
    };
    alt.uhr = Some(UHR + modellwahl::HOECHSTDAUER_MS + 1);
    assert_eq!(
        lauf(&alt, &worker(), ["PATH"]),
        Fehler::ModellwahlNichtGeprueft
    );
}

#[test]
fn step_4b_says_whether_the_model_thinks() {
    use start::Startform;
    for (modelle, denkt) in [(QWEN, false), (QWEN_DENKT, true)] {
        let s = Attrappe {
            liste: Some(liste("pi", modelle)),
            ..Attrappe::neu(&pi())
        };
        let (ordner, konfig, gelesen) = super::konfig_und_einstellungen(&s).expect("step 3");
        let ort = &ordner.ort;
        let g = super::route_pruefen(&s, &pi(), ort, &konfig, &gelesen, true).expect("step 4b");
        assert_eq!(g.denkt, denkt, "{modelle}");
        assert_eq!(g.start.arbeitsordner(), r"C:\heim\beispiel\arbeit");
        // without --worker there is no measurement and nothing thinks
        let g = super::route_pruefen(&s, &pi(), ort, &konfig, &gelesen, false).expect("step 4");
        assert!(!g.denkt);
    }
}

#[test]
fn step_4b_reads_the_company_default_in_admin_and_compares_the_values_of_the_admins() {
    use regelebenen::vorgabe::{Vorgabefehler, laden};
    let geladen = |text: &str| laden(text.as_bytes()).map(Some);
    // the list without asking `[shell]` in the settings file and in the default of the firm alike
    let liste = EINST.replacen(
        r#","kundendaten_an_cloud""#,
        r#","harness":{"copilot":{"werkzeuge_ohne_rueckfrage":["shell"]}},"kundendaten_an_cloud""#,
        1,
    );
    assert_ne!(liste, EINST);
    let welt = |einst: &str, firmenvorgabe| {
        let mut s = Attrappe {
            firmenvorgabe,
            ..Attrappe::neu(&copilot())
        };
        s.verwaltet
            .insert(VORGABE.to_owned(), Ok(Some(einst.as_bytes().to_vec())));
        s.einst
            .insert(EINST_PFAD.to_owned(), Some(einst.as_bytes().to_vec()));
        s
    };
    let schritt_4b = |s: &Attrappe| {
        let (ordner, konfig, gelesen) = super::konfig_und_einstellungen(s).expect("step 3");
        super::route_pruefen(s, &copilot(), &ordner.ort, &konfig, &gelesen, false).map(|_| ())
    };
    let an = r#"{"admins":[],"leseklassen":[],"werte":{"optionen.copilot_ohne_rueckfrage":true}}"#;
    let ohne = r#"{"admins":[],"leseklassen":[]}"#;
    for (einst, firmenvorgabe, soll) in [
        // without a value of the firm in the file: only an invalid company default ends the start
        (EINST, Err(Vorgabefehler::DateiUnsicher), Ok(())),
        (
            EINST,
            Err(Vorgabefehler::Ladefehler),
            Err(Fehler::VorgabeUnsicher),
        ),
        (EINST, geladen(ohne), Ok(())),
        (
            EINST,
            geladen(
                r#"{"admins":[],"leseklassen":[],"werte":{"optionen.copilot_telemetrie":"an"}}"#,
            ),
            Err(Fehler::VorgabeUnsicher),
        ),
        // a missing file has no value of the firm: a start without these values runs
        (EINST, Ok(None), Ok(())),
        // the list needs the switch of the firm; with wrong rights it is unsafe, without a file it is wider
        (liste.as_str(), geladen(an), Ok(())),
        (
            liste.as_str(),
            geladen(ohne),
            Err(Fehler::VorgabeAdminErweitert),
        ),
        (
            liste.as_str(),
            Err(Vorgabefehler::DateiUnsicher),
            Err(Fehler::VorgabeUnsicher),
        ),
        (liste.as_str(), Ok(None), Err(Fehler::VorgabeAdminErweitert)),
    ] {
        let s = welt(einst, firmenvorgabe.clone());
        assert_eq!(schritt_4b(&s), soll, "{einst} {firmenvorgabe:?}");
        // one read, of the file in `admin\` below `%ProgramData%` of the system
        assert_eq!(
            *s.firma.borrow(),
            vec![r"C:\ProgramData\agent-workbench\admin\firmenvorgabe.json".to_owned()]
        );
    }
    // the whole order ends with the same code, before step 5
    let s = welt(&liste, geladen(ohne));
    assert_eq!(
        lauf(&s, &os(&[START]), ["PATH"]),
        Fehler::VorgabeAdminErweitert
    );
    let s = welt(EINST, Err(Vorgabefehler::Ladefehler));
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::VorgabeUnsicher);
}

// ---- Step 6a: the enclosure file -------------------------------------------------------------------------------------------

mod schritt_6a {
    use std::cell::{Cell, RefCell};
    use std::io::Read;
    use std::rc::Rc;

    use einschluss::konfig_windows::{
        DateisystemFehler, KonfigFehler, Ordner, OrdnerFehler, Wurzeln,
    };

    use crate::einschlussdatei::{
        Einschluss, EinschlussSystem, Grund, LESEN_MAX, ort, schutzordner,
    };
    use crate::fehler::Fehler;

    const WURZEL: &str = r"C:\heim\beispiel\Projekte";
    const PROGRAMM: &str = r"C:\heim\beispiel\Programme\harness";

    /// The enclosure file of the stand-in: its bytes, without end ([`Datei::Endlos`], counting what was read), or broken.
    enum Datei {
        Text(std::io::Cursor<Vec<u8>>),
        Endlos(Rc<Cell<usize>>),
        Kaputt,
    }

    impl Read for Datei {
        fn read(&mut self, puffer: &mut [u8]) -> std::io::Result<usize> {
            match self {
                Datei::Text(c) => c.read(puffer),
                Datei::Endlos(gelesen) => {
                    puffer.fill(b' ');
                    gelesen.set(gelesen.get() + puffer.len());
                    Ok(puffer.len())
                }
                Datei::Kaputt => Err(std::io::Error::other("kaputt")),
            }
        }
    }

    /// What the file of the stand-in is.
    enum Inhalt {
        Text(Vec<u8>),
        Endlos(Rc<Cell<usize>>),
        Kaputt,
        Grund(Grund),
    }

    /// The stand-in of step 6a: the file, the protected folders, the missing and the redirected folders, and the calls in order.
    struct System6a {
        inhalt: Inhalt,
        wurzeln: Result<Wurzeln, Grund>,
        fehlt: Vec<&'static str>,
        umgelenkt: Vec<&'static str>,
        /// Stage 11: the final path with `\\?\` of a protected folder by its named path; a path missing here has itself,
        /// `None`: the folder cannot be opened.
        schutz: Vec<(&'static str, Option<&'static str>)>,
        spur: RefCell<Vec<String>>,
        /// The calls of the reading of the protected folders before step 3 ([`pruefen`]), apart from the trace of step 6a.
        vorher: RefCell<Vec<String>>,
    }

    fn beispiel() -> Wurzeln {
        Wurzeln {
            profilordner: r"C:\Users\beispiel".to_owned(),
            windows_ordner: r"C:\Windows".to_owned(),
            programme_ordner: r"C:\Program Files".to_owned(),
        }
    }

    fn json_liste(pfade: &[&str]) -> String {
        let teile: Vec<String> = pfade
            .iter()
            .map(|p| format!("\"{}\"", p.replace('\\', "\\\\")))
            .collect();
        format!("[{}]", teile.join(","))
    }

    fn datei(wurzeln: &[&str], programme: &[&str]) -> Vec<u8> {
        format!(
            r#"{{"fassung":1,"projektwurzeln":{},"programmordner":{},"shell":"powershell"}}"#,
            json_liste(wurzeln),
            json_liste(programme)
        )
        .into_bytes()
    }

    impl System6a {
        /// A good file with one root and one program folder; every folder exists and is not redirected.
        fn gut() -> Self {
            Self::mit(&[WURZEL], &[PROGRAMM])
        }

        fn mit(wurzeln: &[&str], programme: &[&str]) -> Self {
            System6a {
                inhalt: Inhalt::Text(datei(wurzeln, programme)),
                wurzeln: Ok(beispiel()),
                fehlt: Vec::new(),
                umgelenkt: Vec::new(),
                schutz: Vec::new(),
                spur: RefCell::default(),
                vorher: RefCell::default(),
            }
        }

        fn spur(&self) -> Vec<String> {
            self.spur.borrow().clone()
        }

        fn vorher(&self) -> Vec<String> {
            self.vorher.borrow().clone()
        }

        /// The reading of the protected folders as the order makes it before step 3 ([`schutzordner`]); its calls go into
        /// [`System6a::vorher`], and the trace starts empty for step 6a.
        fn schutz_vorher(&self) -> Result<einschluss::konfig_windows::Schutzordner, Grund> {
            self.spur.borrow_mut().clear();
            let schutz = schutzordner(self);
            self.vorher.replace(self.spur.take());
            schutz
        }
    }

    /// Step 6a as the order runs it: the protected folders read before ([`System6a::schutz_vorher`]), then the step with them.
    fn pruefen(s: &System6a) -> Result<Einschluss<String>, Grund> {
        let schutz = s.schutz_vorher();
        crate::einschlussdatei::pruefen(s, &schutz)
    }

    /// [`super::super::einschluss_lesen`] in the same way as [`pruefen`].
    fn einschluss_lesen(s: &System6a) -> Result<Einschluss<String>, Fehler> {
        let schutz = s.schutz_vorher();
        super::super::einschluss_lesen(s, &schutz)
    }

    impl Ordner for System6a {
        type Griff = String;

        fn oeffnen(&self, pfad: &str) -> Result<String, OrdnerFehler> {
            self.spur.borrow_mut().push(format!("ordner {pfad}"));
            if self.fehlt.contains(&pfad) {
                Err(OrdnerFehler::Fehlt)
            } else {
                Ok(pfad.to_owned())
            }
        }

        fn nicht_umgelenkt(&self, pfad: &str, _griff: &String) -> Result<(), OrdnerFehler> {
            self.spur.borrow_mut().push(format!("umgelenkt {pfad}"));
            if self.umgelenkt.contains(&pfad) {
                Err(OrdnerFehler::Umgelenkt)
            } else {
                Ok(())
            }
        }
    }

    impl EinschlussSystem for System6a {
        type Einschluss = Datei;

        fn einschluss_oeffnen(&self) -> Result<Datei, Grund> {
            self.spur.borrow_mut().push("einschluss".to_owned());
            match &self.inhalt {
                Inhalt::Text(t) => Ok(Datei::Text(std::io::Cursor::new(t.clone()))),
                Inhalt::Endlos(z) => Ok(Datei::Endlos(Rc::clone(z))),
                Inhalt::Kaputt => Ok(Datei::Kaputt),
                Inhalt::Grund(g) => Err(*g),
            }
        }

        fn wurzeln(&self) -> Result<Wurzeln, Grund> {
            self.spur.borrow_mut().push("wurzeln".to_owned());
            self.wurzeln.clone()
        }

        fn schutz_endpfad(&self, pfad: &str) -> Option<String> {
            self.spur.borrow_mut().push(format!("endpfad {pfad}"));
            match self.schutz.iter().find(|(p, _)| *p == pfad) {
                Some((_, e)) => e.map(str::to_owned),
                None => Some(format!(r"\\?\{pfad}")),
            }
        }
    }

    /// The calls of stage 11 for the protected folders of [`beispiel`]: each one opened for its final path.
    fn endpfad_spur() -> Vec<String> {
        [r"C:\Users\beispiel", r"C:\Windows", r"C:\Program Files"]
            .iter()
            .map(|p| format!("endpfad {p}"))
            .collect()
    }

    fn grund(s: &System6a) -> Option<Grund> {
        pruefen(s).err()
    }

    #[test]
    fn the_place_is_the_folder_of_the_person_below_program_data() {
        let sid = "S-1-5-21-1-2-3-1001";
        let soll = r"C:\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001\einschluss.json";
        assert_eq!(ort(r"C:\ProgramData", sid).as_deref(), Some(soll));
        assert_eq!(ort(r"C:\ProgramData\", sid).as_deref(), Some(soll));
        assert_eq!(
            ort(r"D:\Daten\ProgramData", sid).as_deref(),
            Some(r"D:\Daten\ProgramData\agent-workbench\lauf\S-1-5-21-1-2-3-1001\einschluss.json")
        );
        // the folder of the person has one place, the same as for `lauf.json`
        assert_eq!(
            ort(r"C:\ProgramData", sid),
            crate::konfig_form::ordner_windows(r"C:\ProgramData", sid)
                .map(|o| format!("{o}\\einschluss.json"))
        );
        // no SID, no Windows path: no place
        for (p, s) in [
            (r"C:\ProgramData", "beispiel"),
            (r"C:\ProgramData", "S-1-5-..\\x"),
            (r"\\server\daten", sid),
            ("/heim/beispiel", sid),
        ] {
            assert_eq!(ort(p, s), None, "{p} {s}");
        }
        assert_eq!(LESEN_MAX, 4097);
    }

    #[test]
    fn a_good_file_passes_and_keeps_its_folders_open_in_order() {
        let s = System6a::gut();
        let e = pruefen(&s).expect("good file");
        assert_eq!(e.datei.projektwurzeln, [WURZEL]);
        assert_eq!(e.datei.programmordner, [PROGRAMM]);
        assert_eq!(e.ordner.projektwurzeln, [WURZEL]);
        assert_eq!(e.ordner.programmordner, [PROGRAMM]);
        // the protected folders were read once before, each folder opened once for its final path; 6a reads none of them again
        assert_eq!(s.vorher(), mit_wurzeln(endpfad_spur()));
        assert_eq!(
            s.spur(),
            [
                "einschluss".to_owned(),
                format!("ordner {WURZEL}"),
                format!("ordner {PROGRAMM}"),
                format!("umgelenkt {WURZEL}"),
                format!("umgelenkt {PROGRAMM}"),
            ]
        );
        assert!(einschluss_lesen(&System6a::gut()).is_ok());
    }

    /// `wurzeln` and then the calls `rest`.
    fn mit_wurzeln(rest: Vec<String>) -> Vec<String> {
        let mut alle = vec!["wurzeln".to_owned()];
        alle.extend(rest);
        alle
    }

    /// A fault of the reading before step 3 ends step 6a at its old place: after the file is read and stages 1 to 9 passed. A
    /// file that breaks stage 1 to 9 keeps its own reason.
    #[test]
    fn a_fault_of_the_protected_folders_counts_only_after_stages_1_to_9() {
        for schutz in [Err(Grund::Wurzeln), Err(Grund::Endpfad)] {
            let mut s = System6a::gut();
            s.inhalt = Inhalt::Text(b"{}".to_vec());
            assert_eq!(
                crate::einschlussdatei::pruefen(&s, &schutz).err(),
                Some(Grund::Konfig(KonfigFehler::SchluesselFehlt))
            );
            s.inhalt = Inhalt::Grund(Grund::Oeffnen);
            assert_eq!(
                crate::einschlussdatei::pruefen(&s, &schutz).err(),
                Some(Grund::Oeffnen)
            );
            let s = System6a::gut();
            assert_eq!(
                crate::einschlussdatei::pruefen(&s, &schutz).err(),
                schutz.clone().err()
            );
            // the step itself names and opens no protected folder
            assert_eq!(s.spur(), ["einschluss"]);
        }
    }

    #[test]
    fn a_file_that_cannot_be_opened_or_read_ends_before_anything_else() {
        for g in [Grund::Ort, Grund::Oeffnen] {
            let mut s = System6a::gut();
            s.inhalt = Inhalt::Grund(g);
            assert_eq!(grund(&s), Some(g));
            assert_eq!(s.spur(), ["einschluss"]);
        }
        let mut s = System6a::gut();
        s.inhalt = Inhalt::Kaputt;
        assert_eq!(grund(&s), Some(Grund::Lesen));
        assert_eq!(s.spur(), ["einschluss"]);
    }

    #[test]
    fn stages_1_to_9_end_before_the_protected_folders_are_used() {
        for (text, f) in [
            (&b"{}"[..], KonfigFehler::SchluesselFehlt),
            (&b"\xef\xbb\xbf{}"[..], KonfigFehler::JsonUngueltig),
            (
                &br#"{"fassung":1,"projektwurzeln":["C:\\a"],"programmordner":["C:\\b"],"shell":"bash"}"#[..],
                KonfigFehler::ShellUnbekannt,
            ),
        ] {
            let mut s = System6a::gut();
            s.inhalt = Inhalt::Text(text.to_vec());
            assert_eq!(grund(&s), Some(Grund::Konfig(f)), "{f}");
            assert_eq!(s.spur(), ["einschluss"]);
        }
    }

    #[test]
    fn a_long_file_is_read_up_to_the_limit_and_stage_1_refuses_it() {
        let gelesen = Rc::new(Cell::new(0));
        let mut s = System6a::gut();
        s.inhalt = Inhalt::Endlos(Rc::clone(&gelesen));
        assert_eq!(grund(&s), Some(Grund::Konfig(KonfigFehler::ZuGross)));
        let max = usize::try_from(LESEN_MAX).unwrap_or(usize::MAX);
        assert!(gelesen.get() >= max, "{}", gelesen.get());
        // the reader may fill its buffer once more, never without end
        assert!(gelesen.get() < 64 * max, "{}", gelesen.get());
        let mut s = System6a::gut();
        s.inhalt = Inhalt::Text(vec![b' '; max]);
        assert_eq!(grund(&s), Some(Grund::Konfig(KonfigFehler::ZuGross)));
    }

    #[test]
    fn protected_folders_that_cannot_be_named_end_before_any_folder_is_opened() {
        let mut s = System6a::gut();
        s.wurzeln = Err(Grund::Wurzeln);
        assert_eq!(grund(&s), Some(Grund::Wurzeln));
        assert_eq!(s.vorher(), ["wurzeln"]);
        assert_eq!(s.spur(), ["einschluss"]);
    }

    /// Stage 11 with a redirected profile: the system names `C:\Users\beispiel`, its handle shows `D:\Profile\beispiel`. A root
    /// equal to that final path is refused (69 outside); the counter probe with another final path passes.
    #[test]
    fn stage_11_refuses_a_root_equal_to_the_final_path_of_a_redirected_profile() {
        let echt = r"D:\Profile\beispiel";
        let mut s = System6a::mit(&[echt], &[PROGRAMM]);
        s.schutz = vec![(r"C:\Users\beispiel", Some(r"\\?\D:\Profile\beispiel"))];
        assert_eq!(
            grund(&s),
            Some(Grund::Dateisystem(DateisystemFehler::Geschuetzt))
        );
        assert_eq!(einschluss_lesen(&s).err(), Some(Fehler::EinschlussFehlt));
        // no folder of the file was opened: stage 11 comes before stage 12
        assert!(
            !s.spur().iter().any(|z| z.starts_with("ordner ")),
            "{:?}",
            s.spur()
        );
        // counter probe: the profile lies somewhere else
        let mut s = System6a::mit(&[echt], &[PROGRAMM]);
        s.schutz = vec![(r"C:\Users\beispiel", Some(r"\\?\E:\Profile\beispiel"))];
        assert!(pruefen(&s).is_ok());
        // and without a redirection the same root passes as well
        assert!(pruefen(&System6a::mit(&[echt], &[PROGRAMM])).is_ok());
    }

    /// A protected folder that cannot be opened, or whose final path has not the form of a local Windows path (a share, a
    /// volume without a drive letter), ends step 6a with 69 before any folder of the file is opened (fail closed).
    #[test]
    fn a_protected_folder_that_cannot_be_opened_ends_with_69() {
        for (pfad, endpfad) in [
            (r"C:\Users\beispiel", None),
            (r"C:\Windows", None),
            (r"C:\Program Files", None),
            (
                r"C:\Users\beispiel",
                Some(r"\\?\UNC\server\profile\beispiel"),
            ),
            (r"C:\Users\beispiel", Some(r"\\?\Volume{beispiel}\beispiel")),
            (r"C:\Users\beispiel", Some(r"C:\Users\beispiel")),
        ] {
            let mut s = System6a::gut();
            s.schutz = vec![(pfad, endpfad)];
            assert_eq!(grund(&s), Some(Grund::Endpfad), "{pfad} {endpfad:?}");
            assert_eq!(einschluss_lesen(&s).err(), Some(Fehler::EinschlussFehlt));
            assert_eq!(
                s.vorher().last(),
                Some(&format!("endpfad {pfad}")),
                "the first failure ends the reading of stage 11"
            );
            assert!(!s.spur().iter().any(|z| z.starts_with("ordner ")));
        }
    }

    /// The list of the VM (addendum "Stand des Baus"), with a stand-in file system: a program folder below a project root is
    /// stage 10; a root equal to the profile, `C:\Windows`, `C:\Program Files`, or `C:\Users` is stage 11; a missing folder 12;
    /// a redirected one 13.
    #[test]
    fn the_stages_10_to_13_of_the_vm_list_each_give_their_reason() {
        let mut faelle: Vec<(System6a, DateisystemFehler)> = vec![(
            System6a::mit(&[WURZEL], &[r"C:\heim\beispiel\Projekte\werkzeug"]),
            DateisystemFehler::Ueberlappt,
        )];
        for w in [
            r"C:\Users\beispiel",
            r"C:\Windows",
            r"C:\Program Files",
            r"C:\Users",
        ] {
            faelle.push((
                System6a::mit(&[w], &[PROGRAMM]),
                DateisystemFehler::Geschuetzt,
            ));
        }
        let mut fehlt = System6a::gut();
        fehlt.fehlt = vec![PROGRAMM];
        faelle.push((fehlt, DateisystemFehler::Fehlt));
        let mut umgelenkt = System6a::gut();
        umgelenkt.umgelenkt = vec![WURZEL];
        faelle.push((umgelenkt, DateisystemFehler::Umgelenkt));
        for (s, f) in &faelle {
            assert_eq!(grund(s), Some(Grund::Dateisystem(*f)), "{f}");
        }
        // counter probes: a sibling of the root, below the profile
        for s in [
            System6a::mit(&[WURZEL], &[r"C:\heim\beispiel\Projekte2"]),
            System6a::mit(&[r"C:\Users\beispiel\Projekte"], &[PROGRAMM]),
        ] {
            assert!(pruefen(&s).is_ok());
        }
    }

    /// Every reason is the one line of contract 1 with 69 outside; it names no path and no SID.
    #[test]
    fn every_reason_is_69_einschluss_fehlt_outside() {
        let gruende = [
            Grund::Ort,
            Grund::Oeffnen,
            Grund::Lesen,
            Grund::Wurzeln,
            Grund::Endpfad,
            Grund::Konfig(KonfigFehler::ZuGross),
            Grund::Konfig(KonfigFehler::PfadForm),
            Grund::Dateisystem(DateisystemFehler::Ueberlappt),
            Grund::Dateisystem(DateisystemFehler::Geschuetzt),
            Grund::Dateisystem(DateisystemFehler::Fehlt),
            Grund::Dateisystem(DateisystemFehler::Umgelenkt),
            Grund::Dateisystem(DateisystemFehler::System),
        ];
        for g in gruende {
            let f = g.fehler();
            assert_eq!(f, Fehler::EinschlussFehlt, "{g:?}");
            assert_eq!(f.exitcode(), 69);
            assert_eq!(
                f.zeile(),
                "lauf.einschluss_fehlt: Einschluss nicht verfuegbar\n"
            );
        }
        let mut s = System6a::mit(&[r"C:\Users"], &[PROGRAMM]);
        assert_eq!(einschluss_lesen(&s).err(), Some(Fehler::EinschlussFehlt));
        s.inhalt = Inhalt::Grund(Grund::Oeffnen);
        assert_eq!(einschluss_lesen(&s).err(), Some(Fehler::EinschlussFehlt));
    }

    #[test]
    fn the_codes_inside_are_those_of_the_contract() {
        assert_eq!(
            Grund::Konfig(KonfigFehler::ZuGross).code(),
            Some("einschluss.zu_gross")
        );
        assert_eq!(
            Grund::Dateisystem(DateisystemFehler::Umgelenkt).code(),
            Some("einschluss.pfad_umgelenkt")
        );
        for g in [
            Grund::Ort,
            Grund::Oeffnen,
            Grund::Lesen,
            Grund::Wurzeln,
            Grund::Endpfad,
            Grund::Dateisystem(DateisystemFehler::System),
        ] {
            assert_eq!(g.code(), None, "{g:?}");
        }
    }
}

// ---- Steps 5 to 6b through the order: the chain after step 4b ---------------------------------------------------------------

/// `arbeitsordner` of [`start_win`].
const ARBEIT: &str = r"C:\heim\beispiel\arbeit";
/// The project root of the enclosure file of the stand-in, above [`ARBEIT`].
const ARBEIT_WURZEL: &str = r"C:\heim\beispiel";
/// The program folder of the enclosure file, outside every project root and every protected folder.
const ARBEIT_PROGRAMM: &str = r"C:\Programme\Werkbank";
const DATEN_LOKAL: &str = r"C:\Users\beispiel\AppData\Local\agent-workbench";
const DATEN_PROGRAMM: &str = r"C:\ProgramData\agent-workbench";

static ZAEHLER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The state folder of the marks of one stand-in: a folder of the test, made at the first call of step 5b and removed at the
/// end.
struct Zustand(std::path::PathBuf);

impl Zustand {
    fn neu() -> Zustand {
        let n = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Zustand(std::env::temp_dir().join(format!("lauf-ablauf-win-{}-{n}", std::process::id())))
    }
}

impl Drop for Zustand {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The state folder of the marks through `std`.
struct StdAblage(std::path::PathBuf);

impl crate::marke_win::Ablage for StdAblage {
    fn sperrdatei(&self) -> std::io::Result<std::fs::File> {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.join(crate::marke_win::SPERR_DATEI))
    }

    fn liste(&self) -> std::io::Result<Option<std::fs::File>> {
        match std::fs::File::open(self.0.join(crate::marke_win::MARKEN_DATEI)) {
            Ok(d) => Ok(Some(d)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn anlegen(&self, name: &str) -> std::io::Result<Option<std::fs::File>> {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.0.join(name))
            .map(Some)
    }

    fn umbenennen(&self, name: &str) -> std::io::Result<()> {
        std::fs::rename(
            self.0.join(name),
            self.0.join(crate::marke_win::MARKEN_DATEI),
        )
    }

    fn weg(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
}

/// An enclosure file with the project roots `wurzeln` and the program folder [`ARBEIT_PROGRAMM`].
fn einschluss_text(wurzeln: &[&str]) -> Vec<u8> {
    let liste = |pfade: &[&str]| {
        let teile: Vec<String> = pfade
            .iter()
            .map(|p| format!("\"{}\"", p.replace('\\', "\\\\")))
            .collect();
        format!("[{}]", teile.join(","))
    };
    format!(
        r#"{{"fassung":1,"projektwurzeln":{},"programmordner":{},"shell":"powershell"}}"#,
        liste(wurzeln),
        liste(&[ARBEIT_PROGRAMM])
    )
    .into_bytes()
}

impl crate::ordnerschritte::OrdnerSystem for Attrappe {
    type Griff = String;
    type Ablage = StdAblage;

    fn arbeitsordner_oeffnen(
        &self,
        pfad: &Path,
    ) -> Result<String, crate::ordnerschritte::Verweigert> {
        self.spur
            .borrow_mut()
            .push(format!("arbeitsordner {}", pfad.display()));
        self.endpfad
            .clone()
            .ok_or(crate::ordnerschritte::Verweigert::Fehlt)
    }

    fn nicht_umgelenkt(&self, _pfad: &Path, _griff: &String) -> bool {
        self.spur.borrow_mut().push("nicht_umgelenkt".to_owned());
        true
    }

    fn endpfad(&self, griff: &String) -> Option<String> {
        Some(griff.clone())
    }

    fn ablage(&self, _zustand: &Path) -> Option<StdAblage> {
        self.spur.borrow_mut().push("marke".to_owned());
        std::fs::create_dir_all(&self.zustand.0).ok()?;
        Some(StdAblage(self.zustand.0.clone()))
    }

    fn zufall(&self) -> Option<String> {
        Some("a".repeat(32))
    }
}

impl einschluss::konfig_windows::Ordner for Attrappe {
    type Griff = String;

    fn oeffnen(&self, pfad: &str) -> Result<String, einschluss::konfig_windows::OrdnerFehler> {
        self.spur
            .borrow_mut()
            .push(format!("einschlussordner {pfad}"));
        Ok(pfad.to_owned())
    }

    fn nicht_umgelenkt(
        &self,
        _pfad: &str,
        _griff: &String,
    ) -> Result<(), einschluss::konfig_windows::OrdnerFehler> {
        Ok(())
    }
}

impl crate::einschlussdatei::EinschlussSystem for Attrappe {
    type Einschluss = Cursor<Vec<u8>>;

    fn einschluss_oeffnen(&self) -> Result<Cursor<Vec<u8>>, crate::einschlussdatei::Grund> {
        self.spur.borrow_mut().push("einschluss".to_owned());
        // the real form names its place from the same calls as step 3 (`crate::einschlussdatei::ort`)
        if let Some(pfad) = self
            .programmdaten
            .as_deref()
            .zip(self.sid.as_deref())
            .and_then(|(p, s)| crate::einschlussdatei::ort(p, s))
        {
            self.gelesen(&pfad);
        }
        self.einschluss
            .clone()
            .map(Cursor::new)
            .ok_or(crate::einschlussdatei::Grund::Oeffnen)
    }

    fn wurzeln(
        &self,
    ) -> Result<einschluss::konfig_windows::Wurzeln, crate::einschlussdatei::Grund> {
        self.ort_ruf("wurzeln");
        Ok(einschluss::konfig_windows::Wurzeln {
            profilordner: r"C:\Users\beispiel".to_owned(),
            windows_ordner: r"C:\Windows".to_owned(),
            programme_ordner: r"C:\Program Files".to_owned(),
        })
    }

    fn schutz_endpfad(&self, pfad: &str) -> Option<String> {
        self.ort_ruf(&format!("endpfad {pfad}"));
        match self.schutz.get(pfad) {
            Some(e) => e.clone(),
            None => Some(format!(r"\\?\{pfad}")),
        }
    }
}

impl crate::arbeitsordner_win::ArbeitsordnerSystem for Attrappe {
    /// A stand-in for `CompareStringOrdinal` with `bIgnoreCase` TRUE: ASCII case only.
    fn gleich_ordinal(&self, a: &str, b: &str) -> bool {
        a.eq_ignore_ascii_case(b)
    }

    fn datenordner(&self) -> Result<[String; 2], crate::datenordner::DatenordnerFehler> {
        self.ort_ruf("datenordner");
        self.daten.clone()
    }

    /// As `winsys::ordner_schluessel_von`: the final path without `\\?\` in drive form, then the pure rule of the key.
    fn schluessel(&self, griff: &String) -> Option<String> {
        self.spur.borrow_mut().push("schluessel".to_owned());
        crate::datenordner::endpfad(griff).and_then(|p| winsys::ordner_schluessel(p).ok())
    }
}

/// The calls of steps 5 to 6b of a valid start: step 5 with F8 and the mark of 5b, step 6a with its folders, step 6b. The data
/// folders of 6b were read before step 3 ([`Attrappe::orte`]). alt: `datenordner` between 6a and the key.
fn kette_spur() -> Vec<String> {
    vec![
        format!("arbeitsordner {ARBEIT}"),
        "nicht_umgelenkt".to_owned(),
        "marke".to_owned(),
        "einschluss".to_owned(),
        format!("einschlussordner {ARBEIT_WURZEL}"),
        format!("einschlussordner {ARBEIT_PROGRAMM}"),
        "schluessel".to_owned(),
    ]
}

/// The calls before step 3 of a start without the report: after step 2 (one entry, the start file), the drive of the system,
/// then stage 11 (the names, each protected folder once) and the data folders of 6b once.
fn orte_spur() -> Vec<String> {
    [
        "laufwerk",
        "wurzeln",
        r"endpfad C:\Users\beispiel",
        r"endpfad C:\Windows",
        r"endpfad C:\Program Files",
        "datenordner",
    ]
    .iter()
    .map(|w| format!("1 {w}"))
    .collect()
}

/// The places are read once per run, after step 2 and before step 3 (decision of the orchestrator, 02.12.2026, condition 2):
/// the trace of the places names the start file as the only call before them, and step 3 begins with the level right after.
/// No place is opened a second time, not in 6a and not in 6b.
#[test]
fn the_places_are_read_once_after_step_2_and_before_step_3() {
    for args in [os(&[START]), worker()] {
        let s = Attrappe {
            liste: Some(liste("pi", QWEN)),
            ..Attrappe::neu(&pi())
        };
        let f = lauf(&s, &args, ["PATH"]);
        assert_eq!(f, Fehler::EinschlussFehlt);
        // with the report the connection stands first
        let davor = usize::from(args.len() > 1);
        let soll: Vec<String> = orte_spur()
            .iter()
            .map(|z| z.replacen('1', &(1 + davor).to_string(), 1))
            .collect();
        assert_eq!(s.orte(), soll, "{args:?}");
        let spur = s.spur();
        assert_eq!(spur[davor], format!("oeffnen {START}"));
        assert_eq!(spur[davor + 1], ebene_spur(), "step 3 follows the places");
        // the chain ran to its end with the places read before
        assert_eq!(
            ohne_meldung(spur).last().map(String::as_str),
            Some("schluessel")
        );
    }
}

/// An own target of the drive of the system in the session (or a check that fails) ends the start with 78 `lauf.ort_fremd`
/// before step 3: no place is opened, the folder of the person is not opened, and with the report the one line goes out.
#[test]
fn an_own_target_of_the_system_drive_ends_with_78_ort_fremd_before_step_3() {
    let s = Attrappe {
        laufwerk_global: false,
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::OrtFremd);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(
        f.zeile(),
        "lauf.ort_fremd: Ort der Konfiguration unbekannt oder nicht auf dem Laufwerk von Windows\n"
    );
    assert_eq!(s.orte(), ["2 laufwerk"]);
    assert_eq!(
        s.spur(),
        [
            format!("verbinden {}", sockel()),
            format!("oeffnen {START}"),
            "zeile 78 lauf.ort_fremd\n".to_owned(),
        ]
    );
    assert_eq!(s.halt(), Vec::<String>::new());
    // counter probe: the same start with the global drive passes step 3
    let s = Attrappe::neu(&pi());
    assert_ne!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::OrtFremd);
    assert!(s.spur().contains(&ebene_spur()));
}

/// A fault of step 2 ends the start before the places: neither the drive nor a place is asked.
#[test]
fn a_fault_of_step_2_ends_before_the_places() {
    let s = Attrappe {
        datei: Err(Oeffnen::Fehlt),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::DateiUnlesbar);
    assert_eq!(s.orte(), Vec::<String>::new());
}

/// A place that cannot be read before step 3 ends the start at the step that uses it, with its old code: a protected folder at
/// 6a, the data folders at 6b (b), both 69; steps 3 to 5 run as before.
#[test]
fn a_place_that_cannot_be_read_ends_at_its_old_step_with_69() {
    let s = Attrappe {
        schutz: BTreeMap::from([(r"C:\Windows".to_owned(), None)]),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.spur().last().map(String::as_str), Some("einschluss"));
    // the reading stops at the first protected folder that fails, the data folders are still read
    assert_eq!(
        s.orte(),
        [
            "1 laufwerk",
            "1 wurzeln",
            r"1 endpfad C:\Users\beispiel",
            r"1 endpfad C:\Windows",
            "1 datenordner",
        ]
    );
    assert!(s.spur().contains(&ebene_spur()));
    let s = Attrappe {
        daten: Err(crate::datenordner::DatenordnerFehler::Wurzel),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some(r"einschlussordner C:\Programme\Werkbank")
    );
    assert_eq!(s.orte(), orte_spur());
}

#[test]
fn a_valid_start_runs_through_steps_0_to_6b_and_ends_before_6c_with_69() {
    let s = Attrappe {
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(f.exitcode(), 69);
    assert_eq!(f.code(), "lauf.einschluss_fehlt");
    // 1 (the report), 2, 3, 4a, 4b, 5 with F8 and 5b, 6a, 6b, then the one line of the end (step 4 calls nothing)
    let mut soll = vec![format!("verbinden {}", sockel())];
    soll.extend(bis_3());
    soll.extend([
        vorgabe_spur(),
        "uhr".to_owned(),
        format!("liste pi lokal-beispiel {SCHLUESSEL} {UHR}"),
    ]);
    soll.extend(kette_spur());
    soll.push("zeile 69 lauf.einschluss_fehlt\n".to_owned());
    assert_eq!(s.spur(), soll);
    // step 5b marked the final path of the working folder
    let marken =
        std::fs::read_to_string(s.zustand.0.join(crate::marke_win::MARKEN_DATEI)).expect("marks");
    assert!(marken.contains(r"C:\\heim\\beispiel\\arbeit"), "{marken}");
}

#[test]
fn without_worker_the_chain_runs_too_and_no_list_is_read() {
    let s = Attrappe {
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        s.spur(),
        mit(mit(bis_3(), &[vorgabe_spur()]), &kette_spur())
    );
}

#[test]
fn a_fault_of_step_5_ends_there_with_65_before_6a() {
    let s = Attrappe {
        endpfad: None,
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::OrdnerFehlt);
    assert_eq!(f.exitcode(), 65);
    let spur = ohne_meldung(s.spur());
    assert_eq!(spur.last(), Some(&format!("arbeitsordner {ARBEIT}")));
    for spaeter in ["marke", "einschluss", "datenordner", "schluessel"] {
        assert!(!spur.iter().any(|z| z == spaeter), "{spaeter}: {spur:?}");
    }
    assert_eq!(
        s.spur().last().cloned(),
        Some("zeile 65 lauf.ordner_fehlt\n".to_owned())
    );
}

#[test]
fn a_fault_of_step_6a_ends_there_with_69_before_6b() {
    for einschluss in [None, Some(b"{}".to_vec())] {
        let s = Attrappe {
            einschluss,
            liste: Some(liste("pi", QWEN)),
            ..Attrappe::neu(&pi())
        };
        let f = lauf(&s, &worker(), ["PATH"]);
        assert_eq!(f, Fehler::EinschlussFehlt);
        let spur = ohne_meldung(s.spur());
        assert_eq!(spur.last().map(String::as_str), Some("einschluss"));
        for spaeter in ["datenordner", "schluessel"] {
            assert!(!spur.iter().any(|z| z == spaeter), "{spaeter}: {spur:?}");
        }
    }
}

#[test]
fn a_fault_of_step_6b_ends_there_with_69() {
    // the working folder lies below no project root: 6b (a) refuses before the data folders
    let s = Attrappe {
        einschluss: Some(einschluss_text(&[r"C:\heim\anders"])),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    let spur = s.spur();
    assert_eq!(
        spur.last().map(String::as_str),
        Some(r"einschlussordner C:\Programme\Werkbank")
    );
    // the data folders could not be named before step 3: 6b (b) refuses before the key (alt: the last call was `datenordner`
    // in 6b)
    let s = Attrappe {
        daten: Err(crate::datenordner::DatenordnerFehler::Wurzel),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some(r"einschlussordner C:\Programme\Werkbank")
    );
}

#[test]
fn the_folder_of_step_5c_is_the_parent_folder_by_the_windows_rule() {
    use super::startordner;
    for (datei, soll) in [
        (START, Some(r"C:\heim\beispiel")),
        (r"C:\start.json", Some(r"C:\")),
        (r"d:\a\b\start.json", Some(r"d:\a\b")),
        ("start.json", None),
        (r"C:\heim\beispiel\", None),
        ("/heim/beispiel/start.json", None),
        (r"\\server\freigabe\start.json", None),
        (r"heim\start.json", None),
    ] {
        assert_eq!(
            startordner(Path::new(datei)),
            soll.map(std::path::PathBuf::from),
            "{datei}"
        );
    }
}

#[test]
fn a_start_file_without_a_parent_folder_fails_step_5c() {
    let s = Attrappe::neu(&pi());
    let Err(f) = super::vorbereiten(&s, Path::new("start.json"), false) else {
        panic!("a fault before the starter");
    };
    assert_eq!(f, Fehler::StartordnerBelegt);
    assert_eq!(f.exitcode(), 73);
    // the order ends before step 5 opens the folder: nothing of the chain is called
    let spur = s.spur();
    assert_eq!(spur.first().map(String::as_str), Some("oeffnen start.json"));
    assert_eq!(spur.last(), Some(&vorgabe_spur()));
}

// ---- The folder of the person held from step 3 through step 6a; stage 11 with the final paths ----------------------------

/// A valid start opens the folder of the person once, with the own SID, before `lauf.json`, and closes it only after step 6a
/// read `einschluss.json` (and after 6b, at the end of the checks).
#[test]
fn the_folder_of_the_person_is_held_from_step_3_until_after_step_6a() {
    let s = Attrappe {
        liste: Some(liste("pi", QWEN)),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &worker(), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        s.halt(),
        [
            format!("ordner auf {ORDNER} {SID}"),
            "lesen lauf.json".to_owned(),
            "lesen vorgabe.json".to_owned(),
            "lesen einschluss.json".to_owned(),
            "ordner zu".to_owned(),
        ]
    );
    // the chain ran to its end while the folder was open
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.einschluss_fehlt\n")
    );
    // the files are those of the same folder
    assert_eq!(
        crate::einschlussdatei::ort(PROGRAMMDATEN, SID).as_deref(),
        Some(format!(r"{ORDNER}\einschluss.json").as_str())
    );
}

/// A fault after step 3 closes the folder at the end of the order too, and it is opened once only.
#[test]
fn the_folder_of_the_person_is_opened_once_and_closed_after_a_later_fault() {
    let s = Attrappe {
        einschluss: None,
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    let halt = s.halt();
    assert_eq!(
        halt.iter().filter(|z| z.starts_with("ordner auf")).count(),
        1
    );
    assert_eq!(halt.last().map(String::as_str), Some("ordner zu"));
}

/// The folder of the person is missing: 78 `lauf.konfig_fehlt`, and `lauf.json` is never opened.
#[test]
fn a_missing_folder_of_the_person_ends_step_3_with_78_konfig_fehlt() {
    let s = Attrappe {
        lauf_ordner: Err(Oeffnen::Fehlt),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::KonfigFehlt);
    assert_eq!(f.exitcode(), 78);
    assert_eq!(
        s.spur(),
        [
            format!("verbinden {}", sockel()),
            format!("oeffnen {START}"),
            "zeile 78 lauf.konfig_fehlt\n".to_owned(),
        ]
    );
    assert_eq!(s.halt(), [format!("ordner auf {ORDNER} {SID}")]);
}

/// A folder with a right of the person to write (`Offen`), owned by the person (`Fremd`), a junction, no folder, an error of
/// the system: each is 78 `lauf.konfig_kaputt`, and no file in it is opened. A folder on another volume than the folder of Windows
/// (a mount point on the way, a prepared drive) is 78 `lauf.ort_fremd` (decision of the orchestrator, 02.12.2026).
#[test]
fn every_refusal_of_the_folder_of_the_person_ends_step_3_with_78_konfig_kaputt() {
    for e in ALLE {
        if e == Oeffnen::Fehlt {
            continue;
        }
        let s = Attrappe {
            lauf_ordner: Err(e),
            ..Attrappe::neu(&pi())
        };
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(
            f,
            unter_ebene(e, Fehler::KonfigFehlt, Fehler::KonfigKaputt),
            "{e:?}"
        );
        assert_eq!(f.exitcode(), 78);
        assert_eq!(s.spur(), [format!("oeffnen {START}")], "{e:?}");
        assert_eq!(s.halt(), [format!("ordner auf {ORDNER} {SID}")], "{e:?}");
    }
}

/// Stage 11 through the order: the profile is redirected and the project root of the enclosure file is its final path. 69,
/// before 6b; the counter probe with the profile at another place runs to the end before 6c.
#[test]
fn a_root_equal_to_the_final_path_of_a_redirected_profile_ends_6a_with_69() {
    let s = Attrappe {
        schutz: BTreeMap::from([(
            r"C:\Users\beispiel".to_owned(),
            Some(r"\\?\C:\heim\beispiel".to_owned()),
        )]),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.spur().last().map(String::as_str), Some("einschluss"));
    // counter probe: another final path, the chain reaches 6b
    let s = Attrappe {
        schutz: BTreeMap::from([(
            r"C:\Users\beispiel".to_owned(),
            Some(r"\\?\D:\Profile\beispiel".to_owned()),
        )]),
        ..Attrappe::neu(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.spur().last().map(String::as_str), Some("schluessel"));
}

/// A protected folder that cannot be opened ends 6a with 69 before any folder of the enclosure file is opened.
#[test]
fn a_protected_folder_that_cannot_be_opened_ends_6a_with_69() {
    for pfad in [r"C:\Users\beispiel", r"C:\Windows", r"C:\Program Files"] {
        let s = Attrappe {
            schutz: BTreeMap::from([(pfad.to_owned(), None)]),
            ..Attrappe::neu(&pi())
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::EinschlussFehlt, "{pfad}");
        assert_eq!(f.exitcode(), 69);
        let spur = ohne_meldung(s.spur());
        assert_eq!(
            spur.last().map(String::as_str),
            Some("einschluss"),
            "{pfad}"
        );
        assert_eq!(
            s.spur().last().map(String::as_str),
            Some("zeile 69 lauf.einschluss_fehlt\n")
        );
    }
}

// ---- Steps 6c and 6d: the control pipe, `projekt_neu` and the profile (stand-in) ---------------------------------------------

/// The SID of the app container of the stand-in: the answer of the service and the profile name the same one.
const AC_SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

/// The connection of the stand-in: it writes each request into [`Attrappe::steuer`] and answers with the SID [`AC_SID`].
struct SteuerWeg(Spur);

impl super::steuer::Steuerweg for SteuerWeg {
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
        self.0
            .borrow_mut()
            .push(format!("anfrage {}", String::from_utf8_lossy(zeile)));
        Some(format!(r#"{{"ok":true,"sid":"{AC_SID}"}}"#).into_bytes())
    }
}

impl super::steuer::SteuerSystem for Attrappe {
    type Steuer = SteuerWeg;

    fn steuer_oeffnen(&self) -> Option<SteuerWeg> {
        self.steuer.borrow_mut().push("dienst".to_owned());
        self.dienst.then(|| SteuerWeg(Rc::clone(&self.steuer)))
    }

    fn profil(&self, schluessel: &str) -> Option<super::steuer::Projekt> {
        self.steuer
            .borrow_mut()
            .push(format!("profil {schluessel}"));
        Some(super::steuer::Projekt {
            name: "wb.0123456789abcdef0123456789abcdef".to_owned(),
            sid: AC_SID.to_owned(),
        })
    }
}

/// A valid start runs 6c and 6d with the folder key of step 6b, while the handles of steps 3 to 6b are still open, and ends at
/// the grants of step 6d with 69 when the stand-in refuses them (its default). alt: the end at the grants by
/// `plattform::luecke`.
#[test]
fn a_valid_start_runs_6c_and_6d_with_the_key_of_6b_and_ends_at_the_grants() {
    let s = Attrappe::neu(&pi());
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    let steuer = s.steuer.borrow().clone();
    assert_eq!(steuer.len(), 3, "{steuer:?}");
    assert_eq!(steuer[0], "dienst");
    let schluessel = steuer[2]
        .strip_prefix("profil ")
        .expect("the profile last")
        .to_owned();
    assert_eq!(schluessel.len(), 64);
    assert_eq!(
        steuer[1],
        format!(r#"anfrage {{"op":"projekt_neu","ordner":"{schluessel}"}}"#)
    );
    // the key is the one of step 6b and the folder of the person was still open; no helper of step 7 started (fail closed)
    assert_eq!(s.spur().last().map(String::as_str), Some("schluessel"));
    assert!(!s.spur().iter().any(|z| z == "hilfe"));
    assert_eq!(s.halt().last().map(String::as_str), Some("ordner zu"));
}

/// Without the account of the platform service the start ends in step 6c with 69 and sends nothing; a refusal before step 6b
/// never reaches step 6c (counter probe: the step runs only after 6b).
#[test]
fn step_6c_runs_only_after_6b_and_ends_without_the_service_with_69() {
    let mut s = Attrappe::neu(&pi());
    s.dienst = false;
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    assert_eq!(s.steuer.borrow().clone(), vec!["dienst".to_owned()]);
    let mut s = Attrappe::neu(&pi());
    s.einschluss = None;
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    assert!(s.steuer.borrow().is_empty());
}

// ---- Steps 6d (the grants) to 8: the helpers, the places and the starter (stand-in) ------------------------------------------

/// The programs of the configuration of the test ([`konfig_text`]).
const RANGKERN: &str = r"C:\Programme\Werkbank\rangkern.exe";
const MODELLWEG: &str = r"C:\Programme\Werkbank\modellweg.exe";
/// The randomness of the stand-in for the ticket of the run.
const ZUFALL: [u8; crate::schein::ZUFALL_BYTES] = [7; crate::schein::ZUFALL_BYTES];

/// The ticket of the run of a start of the test, drawn from [`ZUFALL`].
fn schein() -> String {
    crate::schein::aus_zufall(&ZUFALL)
}
const KIND: &str = r"C:\Programme\Werkbank\kind.exe";
const OPENCODE: &str = r"C:\Programme\Werkbank\opencode.exe";
/// The name of the app container of the stand-in (its profile, [`super::steuer::SteuerSystem::profil`]).
const AC_NAME: &str = "wb.0123456789abcdef0123456789abcdef";
/// The places of the stand-in.
const SYSTEM: &str = r"C:\Windows";
const AC_ORDNER: &str =
    r"C:\Users\beispiel\AppData\Local\Packages\wb.0123456789abcdef0123456789abcdef\AC";
const LOKAL: &str = r"C:\Users\beispiel\AppData\Local";

/// A helper of the stand-in that runs: when it is dropped, it writes `<program> zu` into [`Attrappe::sitzung`].
struct Hilfe(Spur, String);

impl Drop for Hilfe {
    fn drop(&mut self) {
        self.0.borrow_mut().push(format!("{} zu", self.1));
    }
}

impl Attrappe {
    /// `ordner=zu` once the folder of the person of step 3 is closed, else `ordner=offen`.
    fn ordner(&self) -> &'static str {
        if self.ordner_zu() {
            "ordner=zu"
        } else {
            "ordner=offen"
        }
    }
}

impl super::hilfe::HilfeSystem for Attrappe {
    type Hilfe = Hilfe;

    fn hilfe_starten(
        &self,
        programm: &Path,
        args: &[String],
        umgebung: &[(String, String)],
        _frist: std::time::Duration,
    ) -> Result<(Hilfe, Vec<u8>), super::hilfe::Ausfall> {
        let programm = programm.display().to_string();
        let umgebung: String = umgebung.iter().fold(String::new(), |mut t, (n, w)| {
            t.push_str(" mit ");
            t.push_str(n);
            t.push('=');
            t.push_str(w);
            t
        });
        self.sitzung.borrow_mut().push(format!(
            "hilfe {programm} {} {}{umgebung}",
            args.join(" "),
            self.ordner()
        ));
        let zeile = self
            .hilfen
            .get(&programm)
            .cloned()
            .unwrap_or(Err(super::hilfe::Ausfall::Fehlt))?;
        Ok((Hilfe(Rc::clone(&self.sitzung), programm), zeile))
    }

    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]> {
        self.schein
    }
}

impl super::sitzung::SitzungSystem for Attrappe {
    fn ordner_freigeben(&self, sid: &str, arbeitsordner: &Path, programmordner: &[&Path]) -> bool {
        let programme: Vec<String> = programmordner
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        self.sitzung.borrow_mut().push(format!(
            "freigaben {sid} {} {} {}",
            arbeitsordner.display(),
            programme.join("|"),
            self.ordner()
        ));
        self.freigaben
    }

    fn fenster_freigeben(&self, sid: &str) -> bool {
        self.sitzung.borrow_mut().push(format!("fenster {sid}"));
        self.fenster
    }

    fn plaetze(&self, sid: &str) -> Option<super::sitzung::Plaetze> {
        self.sitzung.borrow_mut().push(format!("plaetze {sid}"));
        self.plaetze.then(|| super::sitzung::Plaetze {
            system: SYSTEM.to_owned(),
            container: AC_ORDNER.to_owned(),
            lokal: LOKAL.to_owned(),
        })
    }

    fn programm_da(&self, pfad: &Path) -> bool {
        self.pruefungen
            .borrow_mut()
            .push(format!("programm {}", pfad.display()));
        self.such_mcp
    }

    fn eintrag_da(&self, pfad: &Path) -> bool {
        self.pruefungen
            .borrow_mut()
            .push(format!("eintrag {}", pfad.display()));
        self.heim_eintrag
    }
}

impl super::uebergabe::StarterSystem for Attrappe {
    type Starter = ();

    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
    ) -> Option<()> {
        let mut v: Vec<String> = umgebung.iter().map(|(n, w)| format!("{n}={w}")).collect();
        v.sort();
        self.sitzung.borrow_mut().push(format!(
            "starter {} in {} mit {}",
            argv.join(" "),
            ordner.display(),
            v.join(";;")
        ));
        self.starter.then_some(())
    }

    fn starter_warten(&self, (): ()) -> Option<i32> {
        self.sitzung.borrow_mut().push("warten".to_owned());
        self.code
    }
}

fn opencode() -> Vec<u8> {
    start_win("opencode", "qwen3:8b", "lokal-beispiel")
}

/// The call of the search process of a start of the test: the pipe from the randomness of the stand-in, the SID of step 6d.
fn such_ruf() -> String {
    format!(
        r"hilfe {RANGKERN} sitzung C:\heim\beispiel\vault --socket \\.\pipe\wb-such-{} --route lokal-beispiel --sitzung s-1 --einstellungen {EINST_PFAD} --protokoll C:\heim\beispiel\AppData\Local\agent-workbench\protokoll --paket-sid {AC_SID} ordner=zu",
        "a".repeat(32)
    )
}

/// The call of the model path of a local start of the test, with the ticket of the run in its environment.
fn modellweg_ruf() -> String {
    format!(
        r"hilfe {MODELLWEG} --betriebsart openai-lokal --sitzung s-1 --route lokal-beispiel --protokoll C:\heim\beispiel\AppData\Local\agent-workbench\protokoll --ziel http://127.0.0.1:11434/v1 --modell qwen3:8b --schluessel-datei {SCHLUESSEL} ordner=zu mit WB_MODELLWEG_SCHEIN={}",
        schein()
    )
}

fn freigaben_ruf(programme: &str) -> String {
    format!("freigaben {AC_SID} {ARBEIT} {programme} ordner=offen")
}

/// The argv of the starter of an `opencode` start of the test: the form `geerbt` with the name of 6d, the working folder, the
/// session and the port of the model path, then the agent.
fn starter_argv_soll() -> String {
    format!(
        "{KIND} --starter geerbt --einschluss {AC_NAME} {ARBEIT} s-1 40001 -- {OPENCODE} --model wb-lokal/qwen3:8b"
    )
}

/// The program of the search tool of the configuration of the test ([`konfig_text`]).
const SUCH_MCP: &str = r"C:\Programme\Werkbank\such-mcp.exe";

/// The pipe of the search of a start of the test, from the randomness of the stand-in ([`such_ruf`]).
fn pipe_soll() -> String {
    format!(r"\\.\pipe\wb-such-{}", "a".repeat(32))
}

/// The command of the search tool of a start of the test: `such-mcp.exe --socket <pipe>`.
fn such_soll() -> Vec<String> {
    vec![SUCH_MCP.to_owned(), "--socket".to_owned(), pipe_soll()]
}

/// The environment of the starter of an `opencode` start of the test, sorted as the stand-in writes it.
fn umgebung_soll(programme: &[String]) -> String {
    let mut v: Vec<String> = super::uebergabe::umgebung(
        "opencode",
        &super::uebergabe::Orte {
            system: SYSTEM,
            container: AC_ORDNER,
            lokal: LOKAL,
            programmordner: programme,
        },
        40001,
        "qwen3:8b",
        None,
        None,
        Some(&such_soll()),
        &schein(),
    )
    .expect("value of the test")
    .into_iter()
    .map(|(n, w)| format!("{n}={w}"))
    .collect();
    v.sort();
    v.join(";;")
}

/// A valid `opencode` start runs steps 6d, 7a, 7b and 8 in this order and ends with the exit code of the agent: the folder
/// grants while the folder of the person is open, then window station and desktop, the folder of the person closed, the search
/// process with the SID of 6d, the model path, the places with the SID, the starter in the working folder with the argv of the
/// form `geerbt` and the port of the ready line, and the wait. Both helpers end only after the starter. With the report
/// exactly the line `laeuft` goes to the service, no line of a fault.
#[test]
fn a_valid_start_runs_6d_7a_7b_and_8_in_order_and_ends_with_the_code_of_the_agent() {
    let s = Attrappe {
        code: Some(7),
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let ende = super::lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(ende, Ende::Agent(7));
    let programme = [ARBEIT_PROGRAMM.to_owned()];
    assert_eq!(
        s.sitzung(),
        [
            freigaben_ruf(ARBEIT_PROGRAMM),
            format!("fenster {AC_SID}"),
            such_ruf(),
            modellweg_ruf(),
            format!("plaetze {AC_SID}"),
            format!(
                "starter {} in {ARBEIT} mit {}",
                starter_argv_soll(),
                umgebung_soll(&programme)
            ),
            "warten".to_owned(),
            format!("{MODELLWEG} zu"),
            format!("{RANGKERN} zu"),
        ]
    );
    let zeilen: Vec<String> = s
        .spur()
        .into_iter()
        .filter(|z| z.starts_with("zeile "))
        .collect();
    assert_eq!(zeilen, ["zeile laeuft\n"]);
    // steps 6c and 6d ran before, with the folder key of 6b
    assert_eq!(s.steuer.borrow().len(), 3);
    // one ticket of the run, drawn once: the same value for the model path and the harness, never in an argv
    let sitzung = s.sitzung();
    assert!(sitzung[3].ends_with(&format!(" mit WB_MODELLWEG_SCHEIN={}", schein())));
    assert!(sitzung[5].contains(&format!("OPENAI_API_KEY={};;", schein())));
    assert!(!starter_argv_soll().contains(&schein()));
}

/// The exit code of the starter, which ends with the code of the agent, is the end of the program, every 32-bit value; a
/// starter without a code is 70 `lauf.intern`.
#[test]
fn the_exit_code_of_the_starter_is_the_end_of_the_program() {
    for code in [0, 1, 7, 255, 256, -1_073_741_510] {
        let s = Attrappe {
            code: Some(code),
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(code));
    }
    let s = Attrappe {
        code: None,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!((f.exitcode(), f.code()), (70, "lauf.intern"));
}

/// The grants come after 6d and before 7a: a refused folder grant ends with 69 before the window grant, a refused window
/// grant ends with 69 too; in both cases no helper and no starter starts, and the line of the fault goes to the service.
#[test]
fn a_refused_grant_ends_with_69_before_any_helper() {
    let s = Attrappe {
        freigaben: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.sitzung(), [freigaben_ruf(ARBEIT_PROGRAMM)]);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.einschluss_fehlt\n")
    );
    let s = Attrappe {
        fenster: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    assert_eq!(
        s.sitzung(),
        [freigaben_ruf(ARBEIT_PROGRAMM), format!("fenster {AC_SID}")]
    );
    // counter probe: a fault of 6c comes before the grants
    let s = Attrappe {
        dienst: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    assert_eq!(s.sitzung(), Vec::<String>::new());
}

/// Every refusal of steps 7a to 8 ends with its code; a helper started before it ends with it, and no starter starts.
#[test]
fn every_refusal_of_steps_7a_to_8_has_its_code_and_ends_the_helpers() {
    use super::hilfe::Ausfall;
    let rangkern_zu = format!("{RANGKERN} zu");
    let modellweg_zu = format!("{MODELLWEG} zu");
    let vor = [freigaben_ruf(ARBEIT_PROGRAMM), format!("fenster {AC_SID}")];
    let fall = |anpassen: &dyn Fn(&mut Attrappe), text: Vec<u8>, soll: Fehler, rest: &[String]| {
        let mut s = Attrappe::bis_zum_starter(&text);
        anpassen(&mut s);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, soll, "{rest:?}");
        assert_eq!(s.sitzung(), mit(vor.to_vec(), rest));
        assert_eq!(
            s.spur().last().cloned(),
            Some(format!("zeile {}", crate::meldezeile::zeile(&soll)))
        );
    };
    // 7a: no program, no readiness, a line out of form
    fall(
        &|s: &mut Attrappe| {
            s.hilfen.remove(RANGKERN);
        },
        opencode(),
        Fehler::SucheFehlt,
        &[such_ruf()],
    );
    // a helper that started and wrote a line out of form ends at once
    for (zeile, rest) in [
        (Err(Ausfall::NichtBereit), vec![such_ruf()]),
        (
            Ok(br#"{"bereit":false}"#.to_vec()),
            vec![such_ruf(), rangkern_zu.clone()],
        ),
    ] {
        fall(
            &|s: &mut Attrappe| {
                s.hilfen.insert(RANGKERN.to_owned(), zeile.clone());
            },
            opencode(),
            Fehler::SucheNichtBereit,
            &rest,
        );
    }
    // 7b: no program, a ready line without a port; the search process ends after the model path
    for (weg, rest) in [
        (
            Err(Ausfall::Fehlt),
            vec![such_ruf(), modellweg_ruf(), rangkern_zu.clone()],
        ),
        (
            Ok(br#"{"bereit":true}"#.to_vec()),
            vec![
                such_ruf(),
                modellweg_ruf(),
                modellweg_zu.clone(),
                rangkern_zu.clone(),
            ],
        ),
    ] {
        fall(
            &|s: &mut Attrappe| {
                s.hilfen.insert(MODELLWEG.to_owned(), weg.clone());
            },
            opencode(),
            Fehler::EinschlussFehlt,
            &rest,
        );
    }
    // between 7a and 7b: the system gives no randomness for the ticket; the search process ran and ends, no model path starts
    fall(
        &|s: &mut Attrappe| s.schein = None,
        opencode(),
        Fehler::EinschlussFehlt,
        &[such_ruf(), rangkern_zu.clone()],
    );
    // 7b: a cloud route has no model path under Windows (the exit is not built); no model path starts
    fall(
        &|_: &mut Attrappe| {},
        copilot(),
        Fehler::EinschlussFehlt,
        &[
            such_ruf().replace("lokal-beispiel", "cloud-beispiel"),
            rangkern_zu.clone(),
        ],
    );
    let bis_8 = [such_ruf(), modellweg_ruf(), format!("plaetze {AC_SID}")];
    // 8: the places cannot be read
    fall(
        &|s: &mut Attrappe| s.plaetze = false,
        opencode(),
        Fehler::EinschlussFehlt,
        &mit(bis_8.to_vec(), &[modellweg_zu.clone(), rangkern_zu.clone()]),
    );
    // 8: pi has no place for its provider file under Windows yet
    fall(
        &|_: &mut Attrappe| {},
        pi(),
        Fehler::HarnessFehlt,
        &mit(bis_8.to_vec(), &[modellweg_zu, rangkern_zu]),
    );
}

/// Step 8: when the process of the starter does not come into being, the start ends with 69 `lauf.harness_fehlt`, nobody
/// waits, and both helpers end after it.
#[test]
fn a_starter_that_does_not_come_into_being_ends_with_69_and_ends_the_helpers() {
    let s = Attrappe {
        starter: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::HarnessFehlt);
    let sitzung = s.sitzung();
    assert!(
        sitzung[sitzung.len() - 3].starts_with("starter "),
        "{sitzung:?}"
    );
    assert_eq!(
        sitzung[sitzung.len() - 2..],
        [format!("{MODELLWEG} zu"), format!("{RANGKERN} zu")]
    );
}

/// The grants name the SID of step 6d, the final path of the working folder and every program folder of the enclosure file,
/// in its order; `winsys::freigaben_setzen` takes the three parent chains from these (the working folder, each program folder,
/// and the folder of the container of the SID). The same program folders make `PATH` of the agent.
#[test]
fn the_grants_name_the_sid_the_working_folder_and_every_program_folder() {
    let zweiter = r"C:\Programme\Node";
    let mut s = Attrappe::bis_zum_starter(&opencode());
    s.einschluss = Some(
        format!(
            r#"{{"fassung":1,"projektwurzeln":["C:\\heim\\beispiel"],"programmordner":["C:\\Programme\\Werkbank","{}"],"shell":"powershell"}}"#,
            zweiter.replace('\\', "\\\\")
        )
        .into_bytes(),
    );
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let sitzung = s.sitzung();
    assert_eq!(
        sitzung[0],
        freigaben_ruf(&format!("{ARBEIT_PROGRAMM}|{zweiter}"))
    );
    let programme = [ARBEIT_PROGRAMM.to_owned(), zweiter.to_owned()];
    assert!(
        sitzung[5].ends_with(&format!(" mit {}", umgebung_soll(&programme))),
        "{sitzung:?}"
    );
    assert!(
        sitzung[5].contains(&format!(
            r"PATH={ARBEIT_PROGRAMM};{zweiter};C:\Windows\System32;"
        )),
        "{sitzung:?}"
    );
}

// ---- Step 8: the search tool of the session and the home of opencode ------------------------------------------------------------

/// The configuration of `opencode` in the environment of the starter, read back as JSON.
fn opencode_konfig_im_starter(s: &Attrappe) -> serde_json::Value {
    let sitzung = s.sitzung();
    let starter = sitzung
        .iter()
        .find(|z| z.starts_with("starter "))
        .expect("a starter");
    let konfig = starter
        .split(";;")
        .find_map(|v| v.split_once("OPENCODE_CONFIG_CONTENT=").map(|(_, w)| w))
        .expect("the configuration");
    serde_json::from_str(konfig).expect("JSON")
}

/// A valid `opencode` start checks the program of the search tool, then the home, and gives opencode the search tool of the
/// session as its only MCP server: `such-mcp.exe --socket <pipe of step 7a>`, and `OPENCODE_DISABLE_PROJECT_CONFIG=1`.
#[test]
fn opencode_gets_the_search_of_the_session_with_its_pipe_as_its_only_mcp_server() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert_eq!(
        s.pruefungen.borrow().clone(),
        [
            format!("programm {SUCH_MCP}"),
            format!(r"eintrag {AC_ORDNER}\.opencode"),
        ]
    );
    let wert = opencode_konfig_im_starter(&s);
    assert_eq!(
        wert["mcp"],
        serde_json::json!({"such-mcp": {"type": "local", "command": such_soll(), "enabled": true}})
    );
    assert!(such_ruf().contains(&format!(" --socket {} ", pipe_soll())));
    let sitzung = s.sitzung();
    assert!(
        sitzung
            .iter()
            .any(|z| z.starts_with("starter ")
                && z.contains(";;OPENCODE_DISABLE_PROJECT_CONFIG=1;;")),
        "{sitzung:?}"
    );
}

/// B under Windows: without its search tool a start of `opencode` or `pi` ends in step 8 with 69 `lauf.harness_fehlt`
/// before the places, the home and the starter; both helpers end. Counter probe: the same start with the program runs.
#[test]
fn a_start_without_its_search_tool_ends_as_harness_missing_before_the_handover() {
    for (text, harness) in [(opencode(), "opencode"), (pi(), "pi")] {
        let s = Attrappe {
            such_mcp: false,
            ..Attrappe::bis_zum_starter(&text)
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::HarnessFehlt, "{harness}");
        assert_eq!(
            s.pruefungen.borrow().clone(),
            [format!("programm {SUCH_MCP}")],
            "{harness}"
        );
        assert_eq!(
            s.sitzung(),
            [
                freigaben_ruf(ARBEIT_PROGRAMM),
                format!("fenster {AC_SID}"),
                such_ruf(),
                modellweg_ruf(),
                format!("{MODELLWEG} zu"),
                format!("{RANGKERN} zu"),
            ],
            "{harness}"
        );
        assert_eq!(
            s.spur().last().map(String::as_str),
            Some("zeile 69 lauf.harness_fehlt\n")
        );
    }
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
}

/// B for each harness: `pi`, `opencode` and `copilot` need the program of the search tool, every other harness does not
/// (`claude` gets no search tool).
#[test]
fn each_harness_with_the_search_tool_needs_its_program() {
    for (harness, noetig) in [
        ("pi", true),
        ("opencode", true),
        ("copilot", true),
        ("claude", false),
    ] {
        for da in [true, false] {
            let s = Attrappe {
                such_mcp: da,
                ..Attrappe::bis_zum_starter(&opencode())
            };
            let soll = if noetig && !da {
                Err(Fehler::HarnessFehlt)
            } else {
                Ok(())
            };
            assert_eq!(
                super::sitzung::such_mcp_pruefen(&s, harness, Path::new(SUCH_MCP)),
                soll,
                "{harness} {da}"
            );
            let gerufen = s.pruefungen.borrow().len();
            assert_eq!(gerufen, usize::from(noetig), "{harness}");
        }
    }
}

/// The home of opencode under Windows: an entry at `<folder of the container>\.opencode` ends a start of `opencode` with 69
/// `lauf.einschluss_fehlt` after the places and before the starter; both helpers end. `pi` is not checked there.
#[test]
fn an_entry_at_dot_opencode_in_the_folder_of_the_container_ends_an_opencode_start() {
    let s = Attrappe {
        heim_eintrag: true,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        s.sitzung(),
        [
            freigaben_ruf(ARBEIT_PROGRAMM),
            format!("fenster {AC_SID}"),
            such_ruf(),
            modellweg_ruf(),
            format!("plaetze {AC_SID}"),
            format!("{MODELLWEG} zu"),
            format!("{RANGKERN} zu"),
        ]
    );
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.einschluss_fehlt\n")
    );
    for (harness, gerufen) in [("opencode", true), ("pi", false), ("copilot", false)] {
        let s = Attrappe {
            heim_eintrag: true,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(
            super::sitzung::opencode_heim_pruefen(&s, harness, AC_ORDNER),
            if gerufen {
                Err(Fehler::EinschlussFehlt)
            } else {
                Ok(())
            },
            "{harness}"
        );
        assert_eq!(s.pruefungen.borrow().len(), usize::from(gerufen));
    }
    assert_eq!(
        super::sitzung::opencode_heim(AC_ORDNER),
        format!(r"{AC_ORDNER}\.opencode")
    );
}
