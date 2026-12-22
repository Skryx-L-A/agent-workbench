//! The order of "Lauf starten" under Windows against a stand-in of the system: every code of steps 0 to 3, the order of the
//! calls, "only standard error" without a connection and "exactly one line" with one.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::{Cursor, Read};
use std::path::Path;
use std::rc::Rc;

use super::uebergabe::Ende;
use super::{Meldeweg, Oeffnen, Verbindung, WinSystem, startdatei_lesen};
use crate::fehler::Fehler;

// The three parts stand in `faelle/` and not in `tests/`: the export takes a folder `tests` only as `crates/<crate>/tests`
// or `crates/<crate>/src/tests` (gate 1 of `publish/baue-repo.sh`). A `#[path]` here is relative to the folder of this file.
#[path = "faelle/ausfuhrtor.rs"]
mod ausfuhrtor;
/// Step 6d, a parent of a project root without the entry of the capability (`lauf.eltern_ohne_eintrag`).
#[path = "faelle/eltern.rs"]
mod eltern;
#[cfg(unix)]
#[path = "faelle/git.rs"]
mod git;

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

    /// The service of the test gives its receipt at once; each read is counted in [`QUITTUNG_GELESEN`] of the thread of the
    /// test, not in the trace, so the traces of the cases stay as they are.
    fn lesen(
        &mut self,
        puffer: &mut [u8],
        _frist: std::time::Duration,
    ) -> crate::meldezeile::Gelesen {
        QUITTUNG_GELESEN.with(|z| z.set(z.get() + 1));
        let q = crate::meldezeile::QUITTUNG;
        let n = q.len().min(puffer.len());
        puffer[..n].copy_from_slice(&q[..n]);
        crate::meldezeile::Gelesen::Daten(n)
    }
}

thread_local! {
    /// The reads of the receipt in the thread of the test ([`Klient`]).
    static QUITTUNG_GELESEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A fault before the starter writes its line and then waits for the receipt (contract `dienst`, section 18, addendum of
/// 11.12.2026); a start that reaches the starter writes `laeuft` and waits for no receipt.
#[test]
fn a_fault_waits_for_the_receipt_after_its_line_and_laeuft_does_not() {
    QUITTUNG_GELESEN.with(|z| z.set(0));
    let mut k = Klient {
        spur: Spur::default(),
    };
    assert_eq!(
        super::fehler_melden(&mut k, &Fehler::FortsetzungFehlt),
        crate::meldezeile::Quittung::Da
    );
    assert_eq!(*k.spur.borrow(), ["zeile 66 lauf.fortsetzung_fehlt\n"]);
    assert_eq!(QUITTUNG_GELESEN.with(std::cell::Cell::get), 1);
    // the whole order: a fault of step 2 ends with its line and one wait for the receipt
    QUITTUNG_GELESEN.with(|z| z.set(0));
    let s = Attrappe {
        datei: Err(Oeffnen::Fehlt),
        ..Attrappe::neu(b"{}")
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Oeffnen::Fehlt.fehler());
    assert_eq!(QUITTUNG_GELESEN.with(std::cell::Cell::get), 1);
    // without the report nothing waits
    QUITTUNG_GELESEN.with(|z| z.set(0));
    let _ = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(QUITTUNG_GELESEN.with(std::cell::Cell::get), 0);
}

/// The stand-in: with or without a listener at the socket, what opening the start file gives, and the world of step 3.
/// Each switch of the world is a field of its own, so a case names the one it changes.
#[allow(clippy::struct_excessive_bools)]
struct Attrappe {
    /// Step 1: a listener at the socket (`Ok`), or the refusal of the connection.
    hoerer: Result<(), Verbindung>,
    /// Steps 5d and 8: the folder `gespraeche` in memory.
    gespraeche: crate::gespraech_win::tests::Welt,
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
    /// Step 6d: what the folder grants give. A refusal by default, so a valid start of the cases of steps 2 to 6d ends at the
    /// grants with 69, as before they were built.
    freigaben: Result<(), Fehler>,
    /// After step 6d: the git folder of the agent that the step gives, taken once; `None` is a start without the gate.
    #[cfg(unix)]
    git: RefCell<Option<crate::git_ordner::Einrichtung>>,
    /// Step 6d: whether the grant of window station and desktop succeeds.
    fenster: bool,
    /// Steps 7a and 7b: what starting a helper gives, by its program; a program missing here is [`super::hilfe::Ausfall::Fehlt`].
    hilfen: BTreeMap<String, Result<Vec<u8>, super::hilfe::Ausfall>>,
    /// Between steps 7a and 7b: the randomness of the system for the ticket of the run, `None`: the system gives none.
    schein: Option<[u8; crate::schein::ZUFALL_BYTES]>,
    /// Step 8: whether the places of the system can be read.
    plaetze: bool,
    /// Step 8: the path of the own program among the places ([`LAUF`] by default).
    programm: &'static str,
    /// Step 8: whether the process of the starter comes into being.
    starter: bool,
    /// Step 8: the exit code of the starter, `None`: it has none.
    code: Option<i32>,
    /// Step 8: whether the program of the search tool is there.
    such_mcp: bool,
    /// Step 8: whether an entry stands at `.opencode` in the folder of the container.
    heim_eintrag: bool,
    /// Step 8: whether the folder of the programs of the cache of `opencode` in the folder of the container is missing or empty.
    cache_bin_leer: bool,
    /// Step 8: the checks of the program of the search tool and of the home, apart from [`Attrappe::sitzung`].
    pruefungen: Spur,
    /// Step 8, `pi`: the files other than the search tool that are not there ([`super::sitzung::SitzungSystem::programm_da`]).
    fehlt: Vec<String>,
    /// Step 8: the files that are a reparse point. The stand-in answers for them as `sys::windows` does for a junction or a
    /// symbolic link (cases `vm_such_mcp_a_regular_file_is_the_program_and_nothing_else` and
    /// `vm_pi_summe_reads_a_regular_file_and_no_reparse_point` in `sys/windows/tests_vm.rs`): no regular file
    /// ([`super::sitzung::SitzungSystem::programm_da`]) and no sum ([`super::sitzung::SitzungSystem::summe`]).
    umgelenkt: Vec<String>,
    /// Step 8, `pi` and `opencode`: the sha256 of each file by its path; a path missing here has none.
    summen: BTreeMap<String, String>,
    /// Step 8, `opencode`: the opens of its program ([`super::sitzung::SitzungSystem::programm_oeffnen`]).
    griffe: Spur,
    /// Step 8, `pi`: what making the session folder gives.
    anlage: super::sitzung::Anlage,
    /// Step 8, `pi`: the entry whose making fails ([`super::sitzung::SitzungSystem::leser_anlegen`]).
    leser_fehlt: Option<String>,
    /// Step 8, `pi`: whether the grants with the folder of its files succeed (the first grants follow [`Attrappe::freigaben`]).
    konfig_freigabe: bool,
    /// Step 8, `pi`: the entries made, written and removed, apart from [`Attrappe::sitzung`]; also the wait for the mark and
    /// the end of the starter.
    dateien: Spur,
    /// Step 8, `pi`: whether the mark of loading comes within its deadline.
    marke_da: bool,
    /// The value each start of the starter got for the channel of the mark.
    kanal: RefCell<Vec<Option<String>>>,
    /// Step 8, `pi`: whether the removal of the session folder succeeds.
    baum_weg: bool,
    /// Steps 7b and 8 of a cloud route: the call of [`super::modellweg::AusgangSystem`] that fails, by the word of its line in
    /// [`Attrappe::sitzung`] (`ordner`, `marke`, `ca`, `loeschen`) or by the name of its file (`zielliste.json`, `ca.crt`,
    /// `.pem`); `None`: every call succeeds.
    ausgang: Option<&'static str>,
    /// The match at each start: the session folders below `sitzungen` that stand already, by name, with what the check of their
    /// hold file gives; such a folder stands until its tree is removed ([`Attrappe::dateien`], `baum`).
    alte: BTreeMap<String, super::sitzung::Haltezustand>,
    /// Step 8: whether making the hold file of the session folder fails.
    halter_fehlt: bool,
    /// The calls of the hold file and of the match, apart from [`Attrappe::dateien`], so the order of the other calls stays.
    abgleich: Spur,
}

impl Attrappe {
    /// Whether the session folder `pfad` is one of [`Attrappe::alte`] whose tree was not removed yet.
    fn alt_steht(&self, pfad: &str) -> bool {
        let name = pfad.rsplit('\\').next().unwrap_or_default();
        self.alte.contains_key(name)
            && !self
                .dateien
                .borrow()
                .iter()
                .any(|z| z.starts_with(&format!("baum {pfad} ")))
    }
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
            hoerer: Ok(()),
            gespraeche: crate::gespraech_win::tests::Welt::leer(),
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
            freigaben: Err(Fehler::EinschlussFehlt),
            #[cfg(unix)]
            git: RefCell::default(),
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
            programm: LAUF,
            starter: true,
            code: Some(0),
            such_mcp: true,
            heim_eintrag: false,
            cache_bin_leer: true,
            pruefungen: Spur::default(),
            fehlt: Vec::new(),
            umgelenkt: Vec::new(),
            summen: BTreeMap::from([
                (HUELLE.to_owned(), crate::gate::PI_HUELLE_SHA256.to_owned()),
                (
                    VORLADER.to_owned(),
                    crate::gate::PI_VORLADER_SHA256.to_owned(),
                ),
                (
                    format!(r"{KONFIG_T}\bunfig.toml"),
                    formate::kette::sha256_hex(BUNFIG.as_bytes()),
                ),
                (RECALL.to_owned(), crate::gate::PI_RECALL_SHA256.to_owned()),
                (
                    OPENCODE.to_owned(),
                    crate::gate::OPENCODE_WINDOWS_SHA256.to_owned(),
                ),
                (
                    gate_opencode::HUELLE_OC.to_owned(),
                    super::uebergabe::OPENCODE_HUELLE_SHA256.to_owned(),
                ),
                (
                    COPILOT_PROGRAMM.to_owned(),
                    super::uebergabe::COPILOT_ATTRAPPEN_SUMME.to_owned(),
                ),
            ]),
            griffe: Spur::default(),
            anlage: super::sitzung::Anlage::Neu,
            leser_fehlt: None,
            konfig_freigabe: true,
            dateien: Spur::default(),
            marke_da: true,
            kanal: RefCell::default(),
            baum_weg: true,
            ausgang: None,
            alte: BTreeMap::new(),
            halter_fehlt: false,
            abgleich: Spur::default(),
        }
    }

    fn dateien(&self) -> Vec<String> {
        self.dateien.borrow().clone()
    }

    /// The world of a start that reaches the starter: the grants succeed.
    fn bis_zum_starter(text: &[u8]) -> Self {
        Attrappe {
            freigaben: Ok(()),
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

    fn verbinden(&self, pfad: &Path) -> Result<Klient, Verbindung> {
        self.spur
            .borrow_mut()
            .push(format!("verbinden {}", pfad.display()));
        self.hoerer.map(|()| Klient {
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
            hoerer: Err(Verbindung::Os(10061)),
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(args), ["PATH"]);
        assert_eq!(f, Fehler::MeldungFehlt, "{args:?}");
        assert_eq!(f.exitcode(), 69);
        assert_eq!(
            f.zeile(),
            "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich (schritt=1.meldung.os, os=10061)\n"
        );
        // no line anywhere but standard error, and the start file is never opened
        assert_eq!(s.spur(), [format!("verbinden {}", sockel())], "{args:?}");
    }
}

/// Every refusal of the connection of step 1 with its fixed line: the code and the reason stay, the word of the cause follows,
/// with the number only for an error number of the system. The line holds no path, no SID and no name.
const VERBINDUNG_ZEILEN: [(Verbindung, &str); 9] = [
    (Verbindung::Form, " (schritt=1.meldung.form)"),
    (
        Verbindung::ElternordnerFremd,
        " (schritt=1.meldung.elternordner_fremd)",
    ),
    (
        Verbindung::ElternordnerOffen,
        " (schritt=1.meldung.elternordner_offen)",
    ),
    (
        Verbindung::ElternordnerUmgelenkt,
        " (schritt=1.meldung.elternordner_umgelenkt)",
    ),
    (
        Verbindung::ElternordnerFehlt,
        " (schritt=1.meldung.elternordner_fehlt)",
    ),
    (
        Verbindung::ElternordnerArt,
        " (schritt=1.meldung.elternordner_art)",
    ),
    // Winsock without its provider (no `SystemRoot` in the environment): WSAEPROVIDERFAILEDINIT
    (Verbindung::Os(10106), " (schritt=1.meldung.os, os=10106)"),
    (Verbindung::Os(10013), " (schritt=1.meldung.os, os=10013)"),
    (Verbindung::Sonst, " (schritt=1.meldung.sonst)"),
];

#[test]
fn every_refusal_of_the_report_names_its_word_and_ends_with_69() {
    for (art, anhang) in VERBINDUNG_ZEILEN {
        let s = Attrappe {
            hoerer: Err(art),
            ..Attrappe::neu(b"{}")
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::MeldungFehlt, "{art:?}");
        assert_eq!(f.exitcode(), 69, "{art:?}");
        let zeile = format!("lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich{anhang}\n");
        assert_eq!(f.zeile(), zeile, "{art:?}");
        assert!(zeile.is_ascii() && zeile.len() <= 200, "{art:?}");
        assert!(!zeile.contains('\\') && !zeile.contains("S-1-"), "{art:?}");
        // the start file is never opened after a refused connection
        assert_eq!(s.spur(), [format!("verbinden {}", sockel())], "{art:?}");
    }
    // counter probe: with a listener step 1 passes and the start goes on to the start file
    let s = Attrappe::neu(b"{}");
    let _ = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(
        s.spur().get(..2),
        Some(
            &[
                format!("verbinden {}", sockel()),
                format!("oeffnen {START}")
            ][..]
        )
    );
}

#[test]
fn every_error_of_winsys_maps_to_one_word_and_a_number_only_from_the_system() {
    use winsys::Fehler as W;
    let soll = [
        (W::Form, Verbindung::Form),
        (W::Fremd, Verbindung::ElternordnerFremd),
        (W::Offen, Verbindung::ElternordnerOffen),
        (W::Umgelenkt, Verbindung::ElternordnerUmgelenkt),
        (W::Fehlt, Verbindung::ElternordnerFehlt),
        (W::Art, Verbindung::ElternordnerArt),
        (W::Os(10106), Verbindung::Os(10106)),
        (W::Os(10061), Verbindung::Os(10061)),
        (W::Os(5), Verbindung::Os(5)),
        (W::Os(-1), Verbindung::Sonst),
        (W::System, Verbindung::Sonst),
        (W::Volume, Verbindung::Sonst),
        (W::Frist, Verbindung::Sonst),
    ];
    for (w, v) in soll {
        assert_eq!(Verbindung::von(w), v, "{w:?}");
    }
    // counter probe: the number 10106 reaches the line unchanged
    assert_eq!(
        Verbindung::von(W::Os(10106)).fehler().zeile(),
        "lauf.meldung_fehlt: Meldung an den Dienst nicht moeglich (schritt=1.meldung.os, os=10106)\n"
    );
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
pub(super) fn konfig_text() -> String {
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
        // the grants of 6d refuse (the default of the stand-in); the cause follows the line of contract 1
        assert_eq!(
            f.zeile(),
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6d.freigabe)\n"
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
            // the line of contract 1, then the cause (decision of the orchestrator, 11.12.2026)
            assert_eq!(
                f.zeile(),
                "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=6a.einschlussdatei)\n"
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

// ---- Steps 5d and 8: the conversation ---------------------------------------------------------------------------------------

impl crate::gespraech_win::GespraechSystem for Attrappe {
    type GespraechOrdner = String;

    fn gespraech_ordner(&self, pfad: &Path) -> Result<String, Oeffnen> {
        self.gespraeche.gespraech_ordner(pfad)
    }

    fn gespraech_datei(&self, pfad: &Path) -> Option<Vec<u8>> {
        self.gespraeche.gespraech_datei(pfad)
    }

    fn gespraech_frei(&self, pfad: &Path) -> bool {
        self.gespraeche.gespraech_frei(pfad)
    }

    fn gespraech_ordner_neu(&self, pfad: &Path) -> Result<(), crate::gespraech_win::Anlegen> {
        self.gespraeche.gespraech_ordner_neu(pfad)
    }

    fn gespraech_datei_neu(
        &self,
        pfad: &Path,
        inhalt: &[u8],
    ) -> Result<(), crate::gespraech_win::Anlegen> {
        self.gespraeche.gespraech_datei_neu(pfad, inhalt)
    }

    fn gespraech_umbenennen(
        &self,
        ordner: &String,
        alt: &Path,
        neu: &str,
    ) -> Result<(), crate::gespraech_win::Umbenennen> {
        self.gespraeche.gespraech_umbenennen(ordner, alt, neu)
    }
}

/// `gespraeche` of the own configuration of the tests.
const GESPRAECHE: &str = crate::gespraech_win::tests::GESPRAECHE;

/// A start of version 2 of `harness` (session `s-1`), `fortsetzung_von` as JSON text.
fn start_f2(harness: &str, fortsetzung_von: &str) -> Vec<u8> {
    format!(
        r#"{{"fassung":2,"sitzung":"s-1","fortsetzung_von":{fortsetzung_von},"harness":"{harness}","modell":"qwen3:8b","route":"lokal-beispiel","kunde":"k-beispiel","arbeitsordner":"C:\\heim\\beispiel\\arbeit","effort":null,"name":null}}"#
    )
    .into_bytes()
}

/// The bytes of `gespraech.json` of the stand-in at `pfad`.
fn gespraech_text(s: &Attrappe, pfad: &str) -> String {
    match s.gespraeche.eintrag(pfad) {
        Some(crate::gespraech_win::tests::Eintrag::Datei(Some(b))) => {
            String::from_utf8(b).expect("text")
        }
        x => panic!("no file at {pfad}: {x:?}"),
    }
}

/// A valid start makes its conversation in step 8 after the places and before the starter: `gespraeche` (missing before),
/// `gespraeche\s-1` with `gespraech.json` without a key, and for version 2 the empty folder `zustand`. A second run of the same
/// session then ends in step 5d.6 with 73, before any helper; the line of the fault goes to the service.
#[test]
fn a_valid_start_makes_its_conversation_and_a_second_run_ends_in_step_5d_6() {
    for (text, zustand) in [(opencode(), false), (start_f2("opencode", "null"), true)] {
        let s = Attrappe::bis_zum_starter(&text);
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        let ordner = format!(r"{GESPRAECHE}\s-1");
        let inhalt = gespraech_text(&s, &format!(r"{ordner}\gespraech.json"));
        assert!(inhalt.contains(r#""harness":"opencode","#), "{inhalt}");
        assert!(inhalt.ends_with("\"kennung\":null}\n"), "{inhalt}");
        assert_eq!(
            s.gespraeche
                .eintrag(&format!(r"{ordner}\zustand"))
                .is_some(),
            zustand
        );
        let anzahl = s.sitzung().len();
        let fehler = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(
            (fehler.exitcode(), fehler.code()),
            (73, "lauf.sitzung_belegt")
        );
        assert_eq!(
            s.sitzung().len(),
            anzahl,
            "no helper and no grant in the second run"
        );
        assert!(
            s.spur()
                .contains(&"zeile 73 lauf.sitzung_belegt\n".to_owned())
        );
    }
}

/// A start that ends before step 8 makes no conversation: a refused grant (69) leaves `gespraeche` as it was.
#[test]
fn a_start_that_ends_before_step_8_makes_no_conversation() {
    let s = Attrappe::neu(&opencode());
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.gespraeche.eintrag(GESPRAECHE), None);
    assert_eq!(s.gespraeche.spur(), [format!("ordner {GESPRAECHE}")]);
}

/// Under Windows a continuation of `opencode` ends in step 5d.1 with 69 `lauf.fortsetzung_unmoeglich`, since it takes no key from
/// outside: after the mark of step 5b, before step 6a and before any helper, without a look at `gespraeche`, also when a
/// conversation of the predecessor lies there. Nothing is renamed.
#[test]
fn a_continuation_ends_in_step_5d_1_after_the_mark_and_before_6a() {
    let harness = "opencode";
    let s = Attrappe::bis_zum_starter(&start_f2(harness, r#""s-0""#));
    s.gespraeche.setzen(
        GESPRAECHE,
        crate::gespraech_win::tests::Eintrag::Ordner(Ok(())),
    );
    s.gespraeche.vorgaenger(
        "s-0",
        br#"{"fassung":1,"harness":"pi","arbeitsordner":"C:\\heim\\beispiel\\arbeit","route":"lokal-beispiel","kunde":"k-beispiel","kennung":"6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b"}"#,
    );
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(
        (f.exitcode(), f.code()),
        (69, "lauf.fortsetzung_unmoeglich"),
        "{harness}"
    );
    let spur = s.spur();
    assert!(spur.contains(&"marke".to_owned()), "{harness} {spur:?}");
    assert!(
        !spur.contains(&"einschluss".to_owned()),
        "{harness} {spur:?}"
    );
    assert_eq!(s.sitzung(), Vec::<String>::new(), "{harness}");
    assert_eq!(s.gespraeche.spur(), Vec::<String>::new(), "{harness}");
}

/// When the process of the starter does not come into being, a conversation that step 8 renamed goes back to the predecessor;
/// after a starter that ran (with or without a code) it stays with the new session.
#[test]
fn a_renamed_conversation_goes_back_only_when_the_starter_does_not_start() {
    use crate::gespraech_win::tests::Eintrag;
    for (starter, code, zurueck) in [
        (false, Some(0), true),
        (true, Some(3), false),
        (true, None, false),
    ] {
        let s = Attrappe {
            starter,
            code,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        s.gespraeche.setzen(GESPRAECHE, Eintrag::Ordner(Ok(())));
        s.gespraeche
            .setzen(&format!(r"{GESPRAECHE}\s-1"), Eintrag::Ordner(Ok(())));
        let z = super::Zurueck {
            gespraeche: std::path::PathBuf::from(GESPRAECHE),
            neu: "s-1".to_owned(),
            alt: "s-0".to_owned(),
            weg: None,
        };
        let (ende, _) = super::uebergeben_oder_zurueck(
            &s,
            &["kind.exe".to_owned()],
            Path::new(ARBEIT),
            &[],
            None::<Klient>,
            None::<super::uebergabe::Ladeprobe<'_, SteuerWeg>>,
            Some(&z),
        );
        assert_eq!(matches!(ende, Ende::Fehler(Fehler::HarnessFehlt)), !starter);
        assert_eq!(
            s.gespraeche
                .eintrag(&format!(r"{GESPRAECHE}\s-0"))
                .is_some(),
            zurueck,
            "{starter} {code:?}"
        );
        assert_eq!(
            s.gespraeche
                .eintrag(&format!(r"{GESPRAECHE}\s-1"))
                .is_some(),
            !zurueck
        );
        // without a renamed conversation nothing is touched
        let s = Attrappe {
            starter,
            code,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        let _ = super::uebergeben_oder_zurueck(
            &s,
            &["kind.exe".to_owned()],
            Path::new(ARBEIT),
            &[],
            None::<Klient>,
            None::<super::uebergabe::Ladeprobe<'_, SteuerWeg>>,
            None,
        );
        assert_eq!(s.gespraeche.spur(), Vec::<String>::new());
    }
}

// ---- Steps 5d and 8: a conversation that continues ---------------------------------------------------------------------------

/// The key of the predecessor `s-0` of the tests.
const KENNUNG_ALT: &str = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";
/// The key a new start draws from the randomness of the stand-in (32 times `a`).
const KENNUNG_NEU: &str = "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa";

/// A world that reaches the starter for a start `s-1` of version 2 of `harness`, with the conversation of `s-0` and the one of a
/// stranger `s-9` at rest, and the place of the conversation below the session folder.
fn welt_mit_vorgaenger(harness: &str, fortsetzung_von: &str) -> (Attrappe, String) {
    use crate::gespraech_win::tests::Eintrag;
    let cloud = harness == "copilot";
    let (modell, route, kunde) = if cloud {
        ("claude-sonnet-5.5", "cloud-beispiel", "null")
    } else {
        ("qwen3:8b", "lokal-beispiel", "\"k-beispiel\"")
    };
    let text = format!(
        r#"{{"fassung":2,"sitzung":"s-1","fortsetzung_von":{fortsetzung_von},"harness":"{harness}","modell":"{modell}","route":"{route}","kunde":{kunde},"arbeitsordner":"C:\\heim\\beispiel\\arbeit","effort":null,"name":null}}"#
    );
    let mut s = Attrappe::bis_zum_starter(text.as_bytes());
    if cloud {
        mit_copilot(&mut s);
    }
    let g = &s.gespraeche;
    g.setzen(GESPRAECHE, Eintrag::Ordner(Ok(())));
    for alt in ["s-0", "s-9"] {
        g.vorgaenger(
            alt,
            format!(
                r#"{{"fassung":1,"harness":"{harness}","arbeitsordner":"C:\\heim\\beispiel\\arbeit","route":"{route}","kunde":{kunde},"kennung":"{KENNUNG_ALT}"}}"#
            )
            .as_bytes(),
        );
        g.setzen(&ruhe(alt), Eintrag::Ordner(Ok(())));
        g.setzen(
            &format!(r"{}\verlauf", ruhe(alt)),
            Eintrag::Datei(Some(alt.as_bytes().to_vec())),
        );
    }
    let ort = crate::gespraech_win::ort(harness).expect("place").gespraech;
    (s, format!(r"{SITZUNG_T}\{ort}"))
}

/// The conversation of `sitzung` at rest.
fn ruhe(sitzung: &str) -> String {
    format!(r"{GESPRAECHE}\{sitzung}\zustand")
}

/// The history of the conversation below `zustand`.
fn verlauf(s: &Attrappe, zustand: &str) -> Option<crate::gespraech_win::tests::Eintrag> {
    s.gespraeche.eintrag(&format!(r"{zustand}\verlauf"))
}

/// The line of the starter, if it ran.
fn starter_zeile(s: &Attrappe) -> Option<String> {
    s.sitzung().into_iter().find(|z| z.starts_with("starter "))
}

/// `pi` and `copilot` continue: the conversation of the predecessor takes the name of the session, moves into its session folder,
/// gets the rights of the container there, and after the starter loses them and moves back, before the session folder goes. The
/// argv ends with the option to continue with the old key, the variable of the harness names the place, and `pi` runs without
/// `--no-session`. The container gets a right on that one place only, and the conversation of the stranger is never touched.
#[test]
fn pi_and_copilot_continue_the_conversation_of_the_predecessor() {
    for (harness, option, variable) in [
        (
            "pi",
            format!("--session {KENNUNG_ALT}"),
            format!(r"PI_CODING_AGENT_SESSION_DIR={SITZUNG_T}\gespraech"),
        ),
        (
            "copilot",
            format!("--resume={KENNUNG_ALT}"),
            format!(r"COPILOT_HOME={SITZUNG_T}\heim"),
        ),
    ] {
        let (s, ort) = welt_mit_vorgaenger(harness, r#""s-0""#);
        let fremd = verlauf(&s, &ruhe("s-9"));
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        let starter = starter_zeile(&s).expect("a starter");
        let (argv, umgebung) = starter.split_once(" mit ").expect("environment");
        assert!(argv.contains(&format!(" {option} in ")), "{argv}");
        assert!(!argv.contains("--no-session"), "{argv}");
        assert!(!argv.contains("--session-id"), "{argv}");
        assert!(umgebung.split(";;").any(|v| v == variable), "{umgebung}");
        assert!(!starter.contains(GESPRAECHE), "{starter}");
        let r = ruhe("s-1");
        assert_eq!(
            s.gespraeche.wege(),
            [
                format!("verschieben {r} nach {ort}"),
                format!("freigeben {ort} {AC_SID}"),
                format!("freigeben {ort} -"),
                format!("verschieben {ort} nach {r}"),
            ]
        );
        assert!(verlauf(&s, &r).is_some(), "{harness}");
        assert_eq!(s.gespraeche.eintrag(&ort), None);
        assert_eq!(s.gespraeche.eintrag(&format!(r"{GESPRAECHE}\s-0")), None);
        assert_eq!(verlauf(&s, &ruhe("s-9")), fremd);
        let text = gespraech_text(&s, &format!(r"{GESPRAECHE}\s-1\gespraech.json"));
        assert!(text.contains(KENNUNG_ALT), "{text}");
        assert!(
            ohne_nach(s.dateien()).contains(&format!("baum {SITZUNG_T}")),
            "{:?}",
            s.dateien()
        );
    }
}

/// A new start of version 2 of `pi` and `copilot` draws a key: the same one stands in `gespraech.json` and in `--session-id`, and its
/// empty conversation goes the same way. `copilot` gets a home in which the container writes, outside the folder of the
/// container. Counter probe: version 1 has no key, no way and, for `pi`, `--no-session`.
#[test]
fn a_new_start_of_version_2_gets_a_key_and_a_place() {
    for harness in ["pi", "copilot"] {
        let (s, ort) = welt_mit_vorgaenger(harness, "null");
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        let starter = starter_zeile(&s).expect("a starter");
        assert!(
            starter.contains(&format!(" --session-id {KENNUNG_NEU} in ")),
            "{starter}"
        );
        assert!(!starter.contains("--no-session"), "{starter}");
        let text = gespraech_text(&s, &format!(r"{GESPRAECHE}\s-1\gespraech.json"));
        assert!(
            text.ends_with(&format!("\"kennung\":\"{KENNUNG_NEU}\"}}\n")),
            "{text}"
        );
        assert_eq!(s.gespraeche.wege().len(), 4);
        assert_eq!(s.gespraeche.eintrag(&ort), None);
        assert!(s.gespraeche.eintrag(&ruhe("s-1")).is_some());
        assert!(verlauf(&s, &ruhe("s-0")).is_some());
        assert_eq!(
            s.dateien()
                .contains(&format!(r"schreiber {SITZUNG_T}\heim {AC_SID} ordner")),
            harness == "copilot"
        );
    }
    let s = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let starter = starter_zeile(&s).expect("a starter");
    assert!(starter.contains(" --no-session "), "{starter}");
    assert!(
        !starter.contains("PI_CODING_AGENT_SESSION_DIR"),
        "{starter}"
    );
    assert_eq!(s.gespraeche.wege(), Vec::<String>::new());
    let text = gespraech_text(&s, &format!(r"{GESPRAECHE}\s-1\gespraech.json"));
    assert!(text.ends_with("\"kennung\":null}\n"), "{text}");
}

/// `pi` gets the channel of its mark and its conversation in one start, new and continued: the value goes through the channel and
/// stands in neither argv nor environment, Bun reads the `bunfig.toml` with the preloader, which was read back, and the same
/// environment names the place of the conversation; the session option stands at the end, `--no-session` nowhere. Counter probe:
/// version 1 keeps the channel and the preloader, with `--no-session` and without a place.
#[test]
fn pi_gets_the_channel_of_the_mark_and_its_conversation_in_one_start() {
    let wert = "a".repeat(32);
    let ort = format!(r"PI_CODING_AGENT_SESSION_DIR={SITZUNG_T}\gespraech");
    let bunfig = format!(r"{KONFIG_T}\bunfig.toml");
    for (s, option) in [
        (
            welt_mit_vorgaenger("pi", "null").0,
            Some(format!("--session-id {KENNUNG_NEU}")),
        ),
        (
            welt_mit_vorgaenger("pi", r#""s-0""#).0,
            Some(format!("--session {KENNUNG_ALT}")),
        ),
        (Attrappe::bis_zum_starter(&pi()), None),
    ] {
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        // the channel and its preloader
        assert_eq!(*s.kanal.borrow(), [Some(wert.clone())], "{option:?}");
        let dateien = s.dateien();
        assert!(dateien.contains(&format!("leser {bunfig} {AC_SID} {BUNFIG}")));
        assert!(s.pruefungen.borrow().contains(&format!("summe {bunfig}")));
        let starter = starter_zeile(&s).expect("a starter");
        let (argv, umgebung) = starter.split_once(" mit ").expect("environment");
        assert!(argv.contains(&format!("--config={bunfig}")), "{argv}");
        assert!(!starter.contains("WB_GATE"), "{starter}");
        assert!(!starter.contains(&wert), "{starter}");
        // the conversation
        assert_eq!(
            umgebung.split(";;").filter(|v| *v == ort).count(),
            usize::from(option.is_some()),
            "{umgebung}"
        );
        assert_eq!(argv.contains("--no-session"), option.is_none(), "{argv}");
        match option {
            Some(o) => assert!(argv.contains(&format!(" {o} in ")), "{argv}"),
            None => assert!(!argv.contains("--session"), "{argv}"),
        }
    }
}

/// Every fault on the way into the session folder ends a continuation with 65 before the starter, never with a new conversation:
/// a `zustand` that is missing, a reparse point or foreign, a refused move and refused rights. The conversation then stands
/// under the name of the predecessor again, and the session folder goes. A new start ends with 70.
#[test]
fn a_fault_on_the_way_in_ends_with_65_and_everything_goes_back() {
    use crate::gespraech_win::tests::Eintrag;
    for harness in ["pi", "copilot"] {
        for fall in ["fehlt", "verweis", "offen", "verschieben", "freigeben"] {
            let (s, ort) = welt_mit_vorgaenger(harness, r#""s-0""#);
            let alt = ruhe("s-0");
            let g = &s.gespraeche;
            match fall {
                "fehlt" => {
                    g.eintraege.borrow_mut().retain(|k, _| !k.starts_with(&alt));
                }
                "verweis" => g.setzen(&alt, Eintrag::Verweis),
                "offen" => g.setzen(&alt, Eintrag::Ordner(Err(Oeffnen::Offen))),
                "verschieben" => g
                    .weg_scheitert
                    .borrow_mut()
                    .push(format!("verschieben {} nach {ort}", ruhe("s-1"))),
                _ => g
                    .weg_scheitert
                    .borrow_mut()
                    .push(format!("freigeben {ort} {AC_SID}")),
            }
            let vorher = g.eintraege.borrow().clone();
            let f = lauf(&s, &os(&[START]), ["PATH"]);
            assert_eq!(
                (f.exitcode(), f.code()),
                (65, "lauf.fortsetzung_kaputt"),
                "{harness} {fall}"
            );
            assert_eq!(starter_zeile(&s), None, "{harness} {fall}");
            assert_eq!(*g.eintraege.borrow(), vorher, "{harness} {fall}");
            assert!(
                ohne_nach(s.dateien()).contains(&format!("baum {SITZUNG_T}")),
                "{harness} {fall}"
            );
        }
        let (s, ort) = welt_mit_vorgaenger(harness, "null");
        s.gespraeche
            .weg_scheitert
            .borrow_mut()
            .push(format!("freigeben {ort} {AC_SID}"));
        assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::Intern);
        assert_eq!(starter_zeile(&s), None);
        assert_eq!(s.gespraeche.eintrag(&ort), None);
    }
}

/// A starter that does not come into being: the conversation leaves the session folder first and then takes the name of the
/// predecessor again, whole.
#[test]
fn a_conversation_goes_back_whole_when_the_starter_does_not_start() {
    for harness in ["pi", "copilot"] {
        let (mut s, _) = welt_mit_vorgaenger(harness, r#""s-0""#);
        s.starter = false;
        let vorher = s.gespraeche.eintraege.borrow().clone();
        assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::HarnessFehlt);
        assert_eq!(*s.gespraeche.eintraege.borrow(), vorher, "{harness}");
    }
}

/// A conversation that cannot leave the session folder after the run (a reparse point the agent made, a file still open) keeps
/// that folder: nothing is deleted and a line names it. The code of the starter stays. Counter probe: without the fault the
/// folder goes ([`pi_and_copilot_continue_the_conversation_of_the_predecessor`]).
#[test]
fn a_conversation_that_cannot_leave_keeps_the_session_folder() {
    for harness in ["pi", "copilot"] {
        for zurueck in [true, false] {
            let (s, ort) = welt_mit_vorgaenger(harness, r#""s-0""#);
            let zeile = if zurueck {
                format!("verschieben {ort} nach {}", ruhe("s-1"))
            } else {
                format!("freigeben {ort} -")
            };
            s.gespraeche.weg_scheitert.borrow_mut().push(zeile);
            assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
            assert!(verlauf(&s, &ort).is_some());
            let dateien = ohne_nach(s.dateien());
            assert_eq!(dateien.last(), Some(&format!("rest {SITZUNG_T}")));
            assert!(
                !dateien
                    .iter()
                    .any(|z| z.starts_with("entfernen ") || z.starts_with("baum ")),
                "{dateien:?}"
            );
        }
    }
}

/// After a hard end of `s-0` its conversation still lies in its session folder. The next start, a continuation of it, brings it
/// back in the match of step 8, before that folder goes, and continues it. Counter probes: while `s-0` still runs its folder is
/// held, so the continuation is 65 and nothing moves; when the way back fails, the folder stays and the answer is 65 too.
#[test]
fn a_conversation_survives_a_hard_end_and_continues() {
    use super::sitzung::Haltezustand;
    for harness in ["pi", "copilot"] {
        for (halt, weg_frei) in [
            (Haltezustand::Tot, true),
            (Haltezustand::Tot, false),
            (Haltezustand::Belegt, true),
        ] {
            let (mut s, ort) = welt_mit_vorgaenger(harness, r#""s-0""#);
            s.alte = BTreeMap::from([("s-0".to_owned(), halt)]);
            let ordner = format!(r"{SITZUNGEN_T}\s-0");
            let dort = ort.replace(SITZUNG_T, &ordner);
            let g = &s.gespraeche;
            assert!(g.verschieben(&ruhe("s-0"), &dort));
            if !weg_frei {
                g.weg_scheitert
                    .borrow_mut()
                    .push(format!("freigeben {dort} -"));
            }
            let ende = super::lauf(&s, &os(&[START]), ["PATH"]);
            let dateien = ohne_nach(s.dateien());
            let fort = halt == Haltezustand::Tot && weg_frei;
            assert_eq!(dateien.contains(&format!("baum {ordner}")), fort);
            if fort {
                assert_eq!(ende, Ende::Agent(0));
                assert!(verlauf(&s, &ruhe("s-1")).is_some());
            } else {
                assert_eq!(ende, Ende::Fehler(Fehler::FortsetzungKaputt));
                assert!(verlauf(&s, &dort).is_some());
                assert_eq!(starter_zeile(&s), None);
                assert!(g.eintrag(&format!(r"{GESPRAECHE}\s-0")).is_some());
            }
        }
    }
}

/// The person deleted `s-0` after its hard end: the service removed its folder in `gespraeche`, and the rest in the session
/// folder goes with that folder at the next start, never back. Counter probe: without `gespraeche` itself nothing is deleted.
#[test]
fn the_rest_of_a_deleted_conversation_goes_with_the_session_folder() {
    use super::sitzung::{Haltezustand, gespraech_zurueckgeben, gespraechsweg};
    for harness in ["pi", "copilot"] {
        let (mut s, ort) = welt_mit_vorgaenger(harness, "null");
        s.alte = BTreeMap::from([("s-0".to_owned(), Haltezustand::Tot)]);
        let ordner = format!(r"{SITZUNGEN_T}\s-0");
        let dort = ort.replace(SITZUNG_T, &ordner);
        let g = &s.gespraeche;
        assert!(g.verschieben(&ruhe("s-0"), &dort));
        let weg_0 = format!(r"{GESPRAECHE}\s-0");
        g.eintraege
            .borrow_mut()
            .retain(|k, _| !k.starts_with(&weg_0));
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        assert!(ohne_nach(s.dateien()).contains(&format!("baum {ordner}")));
        assert_eq!(g.eintrag(&weg_0), None);
        assert!(!g.wege().contains(&format!("freigeben {dort} -")));
        // without `gespraeche`
        let (s, ort) = welt_mit_vorgaenger(harness, "null");
        let g = &s.gespraeche;
        assert!(g.verschieben(&ruhe("s-0"), &ort));
        g.eintraege
            .borrow_mut()
            .retain(|k, _| !k.starts_with(GESPRAECHE));
        let o = crate::gespraech_win::ort(harness).expect("place");
        let w =
            gespraechsweg(Path::new(GESPRAECHE), Path::new(SITZUNGEN_T), "s-1", o).expect("way");
        assert!(g.eintrag(&w.ort).is_some());
        g.weg_scheitert
            .borrow_mut()
            .push(format!("verschieben {} nach {}", w.ort, w.ruhe));
        assert!(!gespraech_zurueckgeben(&s, &w));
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
/// The own program of the stand-in and the folder of the delivered rg of its product folder.
const LAUF: &str = r"C:\Programme\Werkbank\bin\werkbank-lauf.exe";
const RG: &str = r"C:\Programme\Werkbank\lib\rg";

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
        eingabe: Option<&[u8]>,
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
        // the standard input names the bytes of the CA only by what they are, never by their content
        let eingabe = match eingabe {
            None => String::new(),
            Some(CA_SCHLUESSEL) => " eingabe=schluessel".to_owned(),
            Some(b) => format!(" eingabe={} bytes", b.len()),
        };
        self.sitzung.borrow_mut().push(format!(
            "hilfe {programm} {} {}{umgebung}{eingabe}",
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

/// The bytes of the CA of the stand-in: no key material, and never written into a line of [`Attrappe::sitzung`].
const CA_SCHLUESSEL: &[u8] = b"schluessel der attrappe";
const CA_ZERTIFIKAT: &[u8] = b"zertifikat der attrappe";

impl super::modellweg::AusgangSystem for Attrappe {
    fn ca_erzeugen(&self, hosts: &[&str], sitzung: &str) -> Option<super::modellweg::Ca> {
        self.sitzung
            .borrow_mut()
            .push(format!("ca {} {sitzung}", hosts.join(",")));
        (self.ausgang != Some("ca")).then(|| super::modellweg::Ca {
            schluessel: CA_SCHLUESSEL.to_vec(),
            zertifikat: CA_ZERTIFIKAT.to_vec(),
        })
    }

    fn ordner_anlegen(&self, pfad: &Path) -> bool {
        self.sitzung
            .borrow_mut()
            .push(format!("ordner {}", pfad.display()));
        self.ausgang != Some("ordner")
    }

    fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8], leser: Option<&str>) -> bool {
        let pfad = pfad.display().to_string();
        // the line names the bytes of the CA only by what they are, never by their content
        let art = match inhalt {
            CA_SCHLUESSEL => "schluessel".to_owned(),
            CA_ZERTIFIKAT => "zertifikat".to_owned(),
            _ => format!("{} bytes", inhalt.len()),
        };
        self.sitzung
            .borrow_mut()
            .push(format!("datei {pfad} {} {art}", leser.unwrap_or("-")));
        !self.ausgang.is_some_and(|f| pfad.ends_with(f))
    }

    fn datei_loeschen(&self, pfad: &Path) -> bool {
        self.sitzung
            .borrow_mut()
            .push(format!("loeschen {}", pfad.display()));
        self.ausgang != Some("loeschen")
    }

    type Marke = ();

    fn marke_anlegen(&self, pfad: &Path) -> Option<()> {
        self.sitzung
            .borrow_mut()
            .push(format!("marke {}", pfad.display()));
        (self.ausgang != Some("marke")).then_some(())
    }

    fn ordner_loeschen(&self, pfad: &Path) -> bool {
        self.sitzung
            .borrow_mut()
            .push(format!("ordner-weg {}", pfad.display()));
        true
    }

    /// The folder of the sessions is empty: no session of an earlier start is left.
    fn eintraege(&self, pfad: &Path) -> Option<Vec<String>> {
        self.sitzung
            .borrow_mut()
            .push(format!("eintraege {}", pfad.display()));
        Some(Vec::new())
    }

    /// No copy of an earlier session stands in the container: a copy that cannot be made stays a fault of step 8.
    fn bestand(&self, _pfad: &Path) -> super::modellweg::Bestand {
        super::modellweg::Bestand::Keiner
    }
}

impl super::sitzung::SitzungSystem for Attrappe {
    fn ordner_freigeben(
        &self,
        sid: &str,
        arbeitsordner: &Path,
        programmordner: &[&Path],
        leseordner: &[&Path],
    ) -> Result<(), Fehler> {
        let liste = |o: &[&Path]| {
            o.iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("|")
        };
        // the reading folders only when there are some (step 8 of `pi` and `opencode`), so the line of step 6d stays
        let lesen = if leseordner.is_empty() {
            String::new()
        } else {
            format!(" lesen={}", liste(leseordner))
        };
        self.sitzung.borrow_mut().push(format!(
            "freigaben {sid} {} {}{lesen} {}",
            arbeitsordner.display(),
            liste(programmordner),
            self.ordner()
        ));
        // `konfig` as a reading folder: written like the work folder; `konfig_freigabe` makes that write fail
        if !self.konfig_freigabe && leseordner.iter().any(|p| *p == Path::new(KONFIG_T)) {
            return Err(Fehler::EinschlussFehlt);
        }
        self.freigaben.clone()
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
            programm: self.programm.to_owned(),
        })
    }

    fn programm_da(&self, pfad: &Path) -> bool {
        let p = pfad.display().to_string();
        self.pruefungen.borrow_mut().push(format!("programm {p}"));
        if p == SUCH_MCP {
            self.such_mcp
        } else {
            !self.fehlt.contains(&p) && !self.umgelenkt.contains(&p)
        }
    }

    fn eintrag_da(&self, pfad: &Path) -> bool {
        self.pruefungen
            .borrow_mut()
            .push(format!("eintrag {}", pfad.display()));
        self.heim_eintrag
    }

    fn summe(&self, pfad: &Path) -> Option<String> {
        let p = pfad.display().to_string();
        self.pruefungen.borrow_mut().push(format!("summe {p}"));
        if self.umgelenkt.contains(&p) {
            return None;
        }
        self.summen.get(&p).cloned()
    }

    fn programm_oeffnen(&self, pfad: &Path) -> Option<(super::sitzung::Programmgriff, String)> {
        let p = pfad.display().to_string();
        self.griffe.borrow_mut().push(format!("griff {p}"));
        self.summen
            .get(&p)
            .map(|s| (super::sitzung::Programmgriff::attrappe(), s.clone()))
    }

    /// A folder that the exit of step 7b made at the same path ([`super::modellweg::AusgangSystem::ordner_anlegen`]) stands
    /// already, as on the disk.
    fn sitzungsordner_anlegen(&self, pfad: &Path) -> super::sitzung::Anlage {
        let p = pfad.display().to_string();
        self.dateien
            .borrow_mut()
            .push(format!("sitzungsordner {p}"));
        if self.sitzung.borrow().contains(&format!("ordner {p}")) || self.alt_steht(&p) {
            return super::sitzung::Anlage::Besteht;
        }
        self.anlage
    }

    fn halter_anlegen(&self, pfad: &Path) -> Option<super::sitzung::Haltegriff> {
        self.abgleich
            .borrow_mut()
            .push(format!("halter {}", pfad.display()));
        (!self.halter_fehlt).then(super::sitzung::Haltegriff::attrappe)
    }

    /// The state of [`Attrappe::alte`] by the name of the folder of the hold file; a folder missing there is
    /// [`super::sitzung::Haltezustand::Unklar`].
    fn halter_pruefen(&self, pfad: &Path) -> super::sitzung::Haltezustand {
        self.abgleich
            .borrow_mut()
            .push(format!("pruefen {}", pfad.display()));
        // a Windows path: `\` is no separator of `Path` under Linux
        let p = pfad.display().to_string();
        p.rsplit('\\')
            .nth(1)
            .and_then(|n| self.alte.get(n).copied())
            .unwrap_or(super::sitzung::Haltezustand::Unklar)
    }

    fn sitzungsordner_namen(&self, pfad: &Path) -> Option<Vec<String>> {
        self.abgleich
            .borrow_mut()
            .push(format!("namen {}", pfad.display()));
        Some(self.alte.keys().cloned().collect())
    }

    fn leser_anlegen(&self, pfad: &Path, sid: &str, inhalt: Option<&[u8]>) -> bool {
        let p = pfad.display().to_string();
        let was = inhalt.map_or_else(
            || "ordner".to_owned(),
            |b| String::from_utf8_lossy(b).into_owned(),
        );
        self.dateien
            .borrow_mut()
            .push(format!("leser {p} {sid} {was}"));
        self.leser_fehlt.as_deref() != Some(p.as_str())
    }

    fn konfig_anlegen(&self, pfad: &Path, sid: &str) -> bool {
        let p = pfad.display().to_string();
        self.dateien.borrow_mut().push(format!("konfig {p} {sid}"));
        self.leser_fehlt.as_deref() != Some(p.as_str())
    }

    fn schreiber_anlegen(&self, pfad: &Path, sid: &str) -> bool {
        let p = pfad.display().to_string();
        self.dateien
            .borrow_mut()
            .push(format!("schreiber {p} {sid} ordner"));
        self.leser_fehlt.as_deref() != Some(p.as_str())
    }

    fn leer_oder_fehlt(&self, pfad: &Path) -> bool {
        self.pruefungen
            .borrow_mut()
            .push(format!("leer {}", pfad.display()));
        self.cache_bin_leer
    }

    /// Writes the removal with the number of entries of [`Attrappe::sitzung`] so far, so a case sees whether it came after the
    /// end of the starter.
    fn entfernen(&self, pfad: &Path) {
        let n = self.sitzung.borrow().len();
        self.dateien
            .borrow_mut()
            .push(format!("entfernen {} nach {n}", pfad.display()));
    }

    /// Writes the removal of the tree like [`Self::entfernen`].
    fn sitzung_entfernen(&self, pfad: &Path) -> bool {
        let n = self.sitzung.borrow().len();
        self.dateien
            .borrow_mut()
            .push(format!("baum {} nach {n}", pfad.display()));
        self.baum_weg
    }

    /// Writes the line of a session folder that stays like [`Self::entfernen`].
    fn rest_melden(&self, pfad: &Path) {
        let n = self.sitzung.borrow().len();
        self.dateien
            .borrow_mut()
            .push(format!("rest {} nach {n}", pfad.display()));
    }

    fn gespraech_da(&self, pfad: &Path) -> bool {
        self.gespraeche
            .eintrag(&pfad.display().to_string())
            .is_some()
    }

    fn gespraech_verschieben(&self, von: &Path, nach: &Path) -> bool {
        self.gespraeche
            .verschieben(&von.display().to_string(), &nach.display().to_string())
    }

    fn gespraech_freigeben(&self, pfad: &Path, sid: Option<&str>) -> bool {
        self.gespraeche.freigeben(&pfad.display().to_string(), sid)
    }
}

/// The product folder of the test: two parents above `programme.kind` of [`konfig_text`].
const HUELLE: &str = r"C:\Programme\lib\gate\pi\wb-gate.js";
const VORLADER: &str = r"C:\Programme\lib\gate\pi\wb-gate-vorlader.cjs";
/// The `bunfig.toml` of a `pi` start of the test: the preloader of the product and nothing else.
const BUNFIG: &str = "preload = [\"C:/Programme/lib/gate/pi/wb-gate-vorlader.cjs\"]\n";
const RECALL: &str = r"C:\Programme\lib\brain\pi\wb-recall.js";
const GATE: &str = r"C:\Programme\bin\wb-gate.exe";
/// The session folder of `pi` of the test and the folder of its files.
const SITZUNG_T: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\sitzungen\s-1";
const KONFIG_T: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\sitzungen\s-1\konfig";

impl super::git::GitSystem for Attrappe {
    fn tor_offen(&self) -> bool {
        false
    }

    /// Writes nothing for a start without a git folder, so the lines of the other cases stay.
    fn git_einrichten(
        &self,
        e: &super::git::Eingabe<'_>,
    ) -> Result<Option<crate::git_ordner::Einrichtung>, Fehler> {
        #[cfg(unix)]
        let g = self.git.take();
        #[cfg(not(unix))]
        let g = None;
        if g.is_some() {
            self.sitzung.borrow_mut().push(format!(
                "git {} {} {}",
                e.sid,
                e.arbeitsordner.display(),
                self.ordner()
            ));
        }
        Ok(g)
    }

    fn objekte_freigeben(&self, sid: &str, _objekte: &Path, setzen: bool) -> bool {
        self.sitzung
            .borrow_mut()
            .push(format!("objekte {sid} {setzen}"));
        true
    }

    fn git_programm(&self) -> Option<String> {
        Some(r"C:\Programme\Git\cmd\git.exe".to_owned())
    }

    fn git_zufall(&self) -> Option<String> {
        Some("b".repeat(32))
    }

    fn git_melden(&self, text: &str) {
        if !text.is_empty() {
            self.sitzung
                .borrow_mut()
                .push(format!("melden {}", text.trim_end()));
        }
    }

    /// A repository without a gitlink and without a new commit.
    fn kurz_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        _umgebung: &[(String, String)],
        _frist: std::time::Duration,
        _ausgabe: crate::git_kurz::Ausgabe,
    ) -> Option<crate::git_kurz::Lauf> {
        self.sitzung.borrow_mut().push(format!(
            "kurz {} {} in {}",
            argv[6],
            argv[10..].join(" "),
            ordner.display()
        ));
        Some(crate::git_kurz::Lauf {
            code: Some(0),
            aus: if argv[10] == "rev-list" { "0\n" } else { "" }.into(),
            fehler: Vec::new(),
        })
    }
}

impl super::uebergabe::StarterSystem for Attrappe {
    type Starter = ();

    fn starter_starten(
        &self,
        argv: &[String],
        ordner: &Path,
        umgebung: &[(String, String)],
        marke: Option<&str>,
    ) -> Option<()> {
        self.kanal.borrow_mut().push(marke.map(str::to_owned));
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

    fn marke_abwarten(&self, pfad: &Path, wert: &str, frist: std::time::Duration) -> bool {
        self.dateien.borrow_mut().push(format!(
            "marke {} {wert} {}s",
            pfad.display(),
            frist.as_secs()
        ));
        self.marke_da
    }

    fn starter_beenden(&self, (): &mut ()) {
        self.dateien.borrow_mut().push("starter beenden".to_owned());
    }
}

/// The wait for the mark of loading of `pi` in the temp folder of the container, with the randomness of the stand-in.
/// A case of the checks of step 8: its name and how it changes the test double.
type Fall<'a> = (&'a str, &'a dyn Fn(&mut Attrappe));

fn marke_soll() -> String {
    let wert = "a".repeat(32);
    format!(r"marke {AC_ORDNER}\Temp\wb-gate-{wert} {wert} 10s")
}

fn opencode() -> Vec<u8> {
    start_win("opencode", "qwen3:8b", "lokal-beispiel")
}

/// The call of the search process of a start of the test: the pipe from the randomness of the stand-in, the SID of step 6d,
/// and the customer of the start (`k-beispiel` on the local route, see `kunde_der_route`).
fn such_ruf() -> String {
    format!(
        r"hilfe {RANGKERN} sitzung C:\heim\beispiel\vault --socket \\.\pipe\wb-such-{} --route lokal-beispiel --sitzung s-1 --einstellungen {EINST_PFAD} --protokoll C:\heim\beispiel\AppData\Local\agent-workbench\protokoll --paket-sid {AC_SID} --kunde k-beispiel ordner=zu",
        "a".repeat(32)
    )
}

/// The session folder of a start of the test below `sitzungen` of the own configuration.
/// The folder of the exit of a cloud route, next to the session folder [`SITZUNG_T`] of the harness.
const SITZUNGSORDNER: &str =
    r"C:\heim\beispiel\AppData\Local\agent-workbench\sitzungen\s-1+ausgang";
/// The folder of the sessions of the own configuration.
const SITZUNGEN: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\sitzungen";

/// The removal of the folder of the exit [`SITZUNGSORDNER`]: its files, the mark last, then the folder.
fn raeumen_ruf() -> Vec<String> {
    [
        format!(r"loeschen {SITZUNGSORDNER}\ca.crt"),
        format!(r"loeschen {SITZUNGSORDNER}\zielliste.json"),
        format!(r"loeschen {SITZUNGSORDNER}\lauf.marke"),
        format!("ordner-weg {SITZUNGSORDNER}"),
    ]
    .to_vec()
}

/// The target list of the cloud route of the test (`ca_zulassung` of the own configuration of the test is `offen`).
fn zielliste_soll() -> String {
    let einst = einstellungen::lesen(EINST.as_bytes()).expect("settings of the test");
    let route = einst.route("cloud-beispiel").expect("route of the test");
    crate::ziele::text(&crate::ziele::ziele(route), "offen")
}

/// The call of the exit of a cloud start of the test, with the ticket of the run in its environment and never in its argv.
fn ausgang_ruf() -> String {
    format!(
        r"hilfe {MODELLWEG} --betriebsart kopf-einsetzen --sitzung s-1 --route cloud-beispiel --protokoll C:\heim\beispiel\AppData\Local\agent-workbench\protokoll --zielliste {SITZUNGSORDNER}\zielliste.json --ca-schluessel - --ca-zertifikat {SITZUNGSORDNER}\ca.crt ordner=zu mit WB_MODELLWEG_SCHEIN={} eingabe=schluessel",
        schein()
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

/// The second grants of `pi` and `opencode` in step 8, with `konfig` as a reading folder, written like the work folder and never
/// checked like a program folder: after the end of the grants of step 6d, so the folder of the person of step 3 is already closed.
fn freigaben_ruf_konfig() -> String {
    format!("freigaben {AC_SID} {ARBEIT} {ARBEIT_PROGRAMM} lesen={KONFIG_T} ordner=zu")
}

/// The argv of the starter of an `opencode` start of the test: the form `geerbt` with the name of 6d, the folder key of 6b, the
/// session and the port of the model path, then the agent.
fn starter_argv_soll() -> String {
    let ordner = ordnerschluessel_soll();
    format!(
        "{KIND} --starter geerbt --einschluss {AC_NAME} {ordner} s-1 40001 -- {OPENCODE} --model wb-lokal/qwen3:8b"
    )
}

/// The folder key of the working folder of the test ([`ARBEIT`]), as step 6b gives it (`winsys::ordner_schluessel`).
fn ordnerschluessel_soll() -> String {
    winsys::ordner_schluessel(ARBEIT).expect("key of the working folder")
}

/// The field `<ordner>` of the starter is the folder key of 6b in the form the starter checks (contract `dienst`, section 21a
/// point 5, Nachtrag 30.11.2026, point 2: 64 lower-case hex characters), never the path of the working folder: with the path the
/// starter ended with exit 64 `wb-dienst: Starter: Aufruf` in the VM on 13.12.2026. The other fields keep the form there.
#[test]
fn the_starter_gets_the_folder_key_of_6b_and_not_the_path() {
    let soll = starter_argv_soll();
    let w: Vec<&str> = soll.split(' ').collect();
    let hex = |s: &str, n: usize| {
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    assert_eq!(&w[1..4], ["--starter", "geerbt", "--einschluss"]);
    assert!(
        w[4].strip_prefix("wb.").is_some_and(|h| hex(h, 32)),
        "{soll}"
    );
    assert!(hex(w[5], 64), "{soll}");
    assert_ne!(w[5], ARBEIT);
    assert_eq!(w[6], "s-1");
    assert_eq!(w[8], "--");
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

/// The environment of the starter of an `opencode` start of the test, sorted as the stand-in writes it: the environment of
/// [`super::uebergabe::umgebung`], whose `PATH` begins with the folder [`RG`] of the delivered rg of the own installation
/// (contract 1, "Suchprogramm rg unter Windows"), with the shell of the gate as the only plugin in `OPENCODE_CONFIG_CONTENT`
/// ([`super::uebergabe::opencode_mit_plugin`]), as every start of `opencode` gets it.
fn umgebung_soll(programme: &[String]) -> String {
    let mut v: Vec<String> = super::uebergabe::umgebung(
        "opencode",
        &super::uebergabe::Orte {
            system: SYSTEM,
            container: AC_ORDNER,
            lokal: LOKAL,
            programmordner: programme,
            rg: RG,
        },
        40001,
        "qwen3:8b",
        None,
        Some(KONFIG_T),
        Some(&such_soll()),
        &schein(),
        None,
    )
    .expect("value of the test")
    .into_iter()
    .map(|(n, w)| {
        let w = if n == "OPENCODE_CONFIG_CONTENT" {
            super::uebergabe::opencode_mit_plugin(&w, gate_opencode::PLUGIN_URL)
                .expect("value of the test")
        } else {
            w
        };
        format!("{n}={w}")
    })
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
            freigaben_ruf_konfig(),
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
    assert!(sitzung[6].contains(&format!("OPENAI_API_KEY={};;", schein())));
    // the folder of configuration of opencode in `konfig`, removed after the end of the starter
    assert_eq!(
        s.dateien(),
        mit(opencode_dateien_soll(), &opencode_raeumen_soll(8))
    );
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
        freigaben: Err(Fehler::EinschlussFehlt),
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.sitzung(), [freigaben_ruf(ARBEIT_PROGRAMM)]);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.einschluss_fehlt\n")
    );
    // a program folder the container may not use: its own code, before the window grant
    let s = Attrappe {
        freigaben: Err(Fehler::ProgrammordnerGesperrt),
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::ProgrammordnerGesperrt);
    assert_eq!(s.sitzung(), [freigaben_ruf(ARBEIT_PROGRAMM)]);
    assert_eq!(
        s.spur().last().map(String::as_str),
        Some("zeile 69 lauf.programmordner_gesperrt\n")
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
#[allow(clippy::too_many_lines)] // one table of every refusal of 7a to 8, in the order of the steps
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
    // 7b of a cloud route: every fault of the exit is 69; the exit ends with its job, the session folder goes, and no model path
    // of another mode starts (no fallback); the key is in no file
    // a start without a customer calls the search process without `--kunde`
    assert!(such_ruf().contains(" --kunde k-beispiel"));
    let such_cloud = such_ruf()
        .replace("lokal-beispiel", "cloud-beispiel")
        .replace(" --kunde k-beispiel", "");
    let vor_dem_zertifikat = [
        such_cloud.clone(),
        format!("eintraege {SITZUNGEN}"),
        format!(r"ordner {SITZUNGSORDNER}"),
        format!(r"marke {SITZUNGSORDNER}\lauf.marke"),
        format!(
            r"datei {SITZUNGSORDNER}\zielliste.json - {} bytes",
            zielliste_soll().len()
        ),
        "ca api.cloud.example,telemetry.cloud.example s-1".to_owned(),
    ];
    let zertifikat = format!(r"datei {SITZUNGSORDNER}\ca.crt - zertifikat");
    for (fehlt, rest) in [
        ("ordner", vor_dem_zertifikat[..3].to_vec()),
        (
            "marke",
            mit(
                vor_dem_zertifikat[..4].to_vec(),
                &[format!("ordner-weg {SITZUNGSORDNER}")],
            ),
        ),
        (
            "zielliste.json",
            mit(vor_dem_zertifikat[..5].to_vec(), &raeumen_ruf()),
        ),
        ("ca", mit(vor_dem_zertifikat.to_vec(), &raeumen_ruf())),
        (
            "ca.crt",
            mit(
                mit(
                    vor_dem_zertifikat.to_vec(),
                    std::slice::from_ref(&zertifikat),
                ),
                &raeumen_ruf(),
            ),
        ),
    ] {
        let mut rest = rest;
        rest.push(rangkern_zu.clone());
        fall(
            &|s: &mut Attrappe| s.ausgang = Some(fehlt),
            copilot(),
            Fehler::EinschlussFehlt,
            &rest,
        );
    }
    // 7b of a cloud route without a fault: the exit runs with its port and its key; step 8 then ends for a harness without a
    // program in the configuration, the exit ends, its session folder goes, and the search process ends last
    let mut rest = mit(
        vor_dem_zertifikat.to_vec(),
        &[zertifikat.clone(), ausgang_ruf(), modellweg_zu.clone()],
    );
    rest.extend(raeumen_ruf());
    rest.push(rangkern_zu.clone());
    fall(
        &|_: &mut Attrappe| {},
        copilot(),
        Fehler::HarnessFehlt,
        &rest,
    );
    // 7b of a cloud route: the exit does not become ready; the session folder goes all the same
    for weg in [
        Err(Ausfall::Fehlt),
        Err(Ausfall::NichtBereit),
        Ok(br#"{"bereit":true}"#.to_vec()),
    ] {
        let mut rest = mit(
            vor_dem_zertifikat.to_vec(),
            &[zertifikat.clone(), ausgang_ruf()],
        );
        // a ready line without a port: the exit ends with the fault inside 7b
        if weg.is_ok() {
            rest.push(modellweg_zu.clone());
        }
        rest.extend(raeumen_ruf());
        rest.push(rangkern_zu.clone());
        fall(
            &|s: &mut Attrappe| {
                s.hilfen.insert(MODELLWEG.to_owned(), weg.clone());
            },
            copilot(),
            Fehler::EinschlussFehlt,
            &rest,
        );
    }
    let bis_8 = [such_ruf(), modellweg_ruf(), format!("plaetze {AC_SID}")];
    // 8: the places cannot be read
    fall(
        &|s: &mut Attrappe| s.plaetze = false,
        opencode(),
        Fehler::EinschlussFehlt,
        &mit(bis_8.to_vec(), &[modellweg_zu.clone(), rangkern_zu.clone()]),
    );
    // 8: pi without the gate program of the product ends before the places
    fall(
        &|s: &mut Attrappe| s.fehlt.push(GATE.to_owned()),
        pi(),
        Fehler::HarnessFehlt,
        &[such_ruf(), modellweg_ruf(), modellweg_zu, rangkern_zu],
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
        sitzung[6].ends_with(&format!(" mit {}", umgebung_soll(&programme))),
        "{sitzung:?}"
    );
    assert!(
        sitzung[6].contains(&format!(
            r"PATH={RG};{ARBEIT_PROGRAMM};{zweiter};C:\Windows\System32;"
        )),
        "{sitzung:?}"
    );
}

/// OPEN 59 of contract `paket` (contract 1, "Suchprogramm rg unter Windows"): `PATH` of the agent starts with the folder
/// `lib\rg` of the product folder of the own program, before every program folder of the enclosure file, so a harness that
/// calls `rg` by its bare name finds the delivered `rg.exe`. The product folder follows the own program path of the system,
/// never the environment: the call names `PATH` in the own environment, and the folder still comes from the program path.
/// Counter-check: without the folder in the field `rg` of the places `PATH` starts with the program folder and the case is red.
#[test]
fn the_path_of_the_agent_starts_with_the_rg_folder_of_the_own_installation() {
    for (programm, soll) in [
        (
            r"C:\Programme\Werkbank\bin\werkbank-lauf.exe",
            r"PATH=C:\Programme\Werkbank\lib\rg;C:\Programme\Werkbank;C:\Windows\System32;",
        ),
        (
            r"D:\Andere Stelle\Werkbank\bin\werkbank-lauf.exe",
            r"PATH=D:\Andere Stelle\Werkbank\lib\rg;C:\Programme\Werkbank;C:\Windows\System32;",
        ),
    ] {
        let s = Attrappe {
            programm,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(
            super::lauf(&s, &os(&[START]), ["PATH", "Path"]),
            Ende::Agent(0)
        );
        let sitzung = s.sitzung();
        let starter = sitzung
            .iter()
            .find(|z| z.starts_with("starter "))
            .expect("the starter starts");
        assert!(starter.contains(soll), "{programm}: {starter}");
        // exactly one variable `PATH` (`HOMEPATH` is another variable)
        let umgebung = starter.split_once(" mit ").map_or("", |(_, u)| u);
        assert_eq!(
            umgebung
                .split(";;")
                .filter(|v| v.starts_with("PATH="))
                .count(),
            1,
            "{starter}"
        );
    }
}

/// An own program path without a product folder (no two parent folders) gives no folder of rg: the start ends with 69
/// `lauf.einschluss_fehlt` after the places, before the starter, and both helpers end. It never starts without the folder.
#[test]
fn an_own_program_without_a_product_folder_ends_with_69_before_the_starter() {
    for programm in [r"C:\werkbank-lauf.exe", "werkbank-lauf.exe", ""] {
        let s = Attrappe {
            programm,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(
            lauf(&s, &os(&[START]), ["PATH"]),
            Fehler::EinschlussFehlt,
            "{programm}"
        );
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
            ],
            "{programm}"
        );
    }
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

/// A valid `opencode` start checks the program of the search tool, then the home, then the bin of the cache in the folder of
/// the container (since 13.12.2026), and gives opencode the search tool of the
/// session as its only MCP server: `such-mcp.exe --socket <pipe of step 7a>`, and `OPENCODE_DISABLE_PROJECT_CONFIG=1`.
#[test]
fn opencode_gets_the_search_of_the_session_with_its_pipe_as_its_only_mcp_server() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert_eq!(
        s.pruefungen.borrow().clone(),
        [
            format!("programm {SUCH_MCP}"),
            format!("programm {GATE}"),
            format!("programm {}", gate_opencode::HUELLE_OC),
            format!("summe {}", gate_opencode::HUELLE_OC),
            format!(r"eintrag {AC_ORDNER}\.opencode"),
            format!(r"leer {AC_ORDNER}\.cache\opencode\bin"),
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

/// (b) A valid `opencode` start makes the session folder, `konfig` and the empty folder `cache` in it, each with the app
/// container as its only reader, names `cache` in `XDG_CACHE_HOME`, and removes them backwards with the rest of `konfig` after
/// the starter.
#[test]
fn opencode_gets_an_empty_read_only_cache_in_its_konfig() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let cache = format!(r"{KONFIG_T}\cache");
    let dateien = s.dateien();
    assert_eq!(
        dateien[..3],
        [
            format!("sitzungsordner {SITZUNG_T}"),
            format!("leser {KONFIG_T} {AC_SID} ordner"),
            format!("leser {cache} {AC_SID} ordner"),
        ]
    );
    assert_eq!(
        dateien.last().and_then(|d| d.split(" nach ").next()),
        Some(format!("baum {SITZUNG_T}").as_str())
    );
    // the removals backwards, with the folder of configuration of opencode before `cache`
    let weg: Vec<String> = dateien
        .iter()
        .filter_map(|d| d.strip_prefix("entfernen "))
        .map(|r| r.split(" nach ").next().expect("a removal").to_owned())
        .collect();
    let soll: Vec<String> = opencode_raeumen_soll(0)
        .iter()
        .filter_map(|d| d.strip_prefix("entfernen "))
        .map(|r| r.split(" nach ").next().expect("a removal").to_owned())
        .collect();
    assert_eq!(
        soll[soll.len() - 3..],
        [cache.clone(), KONFIG_T.to_owned(), SITZUNG_T.to_owned()]
    );
    assert_eq!(weg, soll);
    let starter = pi_starter(&s);
    let xdg = format!("XDG_CACHE_HOME={cache}");
    assert!(
        starter
            .split(" mit ")
            .nth(1)
            .is_some_and(|u| u.split(";;").any(|v| v == xdg)),
        "{starter}"
    );
    assert!(starter.contains(&format!("PATH={RG};")), "{starter}");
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

/// The fixed version of `opencode` under Windows (contract 1, section opencode; decision of the orchestrator, 13.12.2026): step 8
/// opens the program of the configuration once and wants the sha256 `crate::gate::OPENCODE_WINDOWS_SHA256` of exactly that
/// handle. Red against the state before: with another sum, or when the program cannot be opened as a regular file within the
/// limit (no sum), the start ends with 69 `lauf.harness_fehlt` (`schritt=8.opencode_fassung`) before the places and before any
/// file; both helpers end. Counter probe: the right program starts, opened exactly once. `pi` and `copilot` open no program.
/// The sum itself (one other byte at the same length gives another sum) is tested in `winsys` under Windows.
#[test]
fn opencode_starts_only_with_the_program_of_its_fixed_sum_under_windows() {
    let faelle: [Fall<'_>; 2] = [
        ("summe anders", &|s| {
            s.summen
                .insert(OPENCODE.to_owned(), crate::gate::OPENCODE_SHA256.to_owned());
        }),
        ("nicht zu oeffnen", &|s| {
            s.summen.remove(OPENCODE);
        }),
    ];
    for (name, anpassen) in faelle {
        let mut s = Attrappe::bis_zum_starter(&opencode());
        anpassen(&mut s);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(
            (f.exitcode(), f.zeile()),
            (
                69,
                "lauf.harness_fehlt: Harness nicht startbar (schritt=8.opencode_fassung)\n"
                    .to_owned()
            ),
            "{name}"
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
            "{name}"
        );
        assert_eq!(s.dateien(), Vec::<String>::new(), "{name}");
        assert_eq!(
            s.griffe.borrow().clone(),
            [format!("griff {OPENCODE}")],
            "{name}"
        );
        assert_eq!(
            s.spur().last().map(String::as_str),
            Some("zeile 69 lauf.harness_fehlt\n"),
            "{name}"
        );
    }
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert_eq!(s.griffe.borrow().clone(), [format!("griff {OPENCODE}")]);
    for (harness, gerufen) in [("opencode", true), ("pi", false), ("copilot", false)] {
        let s = Attrappe::neu(b"{}");
        assert_eq!(
            super::sitzung::opencode_fassung_pruefen(&s, harness, Path::new(OPENCODE))
                .map(|g| g.is_some()),
            Ok(gerufen),
            "{harness}"
        );
        assert_eq!(s.griffe.borrow().len(), usize::from(gerufen), "{harness}");
    }
}

// ---- Step 8: pi, its files outside the folder of the container and its gate ----------------------------------------------

fn anbieter_soll() -> String {
    super::uebergabe::pi_anbieter("qwen3:8b", false, 40001).expect("value of the test")
}

fn mcp_soll() -> String {
    super::uebergabe::pi_mcp(&such_soll()).expect("value of the test")
}

/// The placeholder files of `pi` in `konfig` and their content, in the order they are made.
const PI_PLATZHALTER: [(&str, &str); 11] = [
    ("auth.json", "{}"),
    ("settings.json", "{}"),
    ("trust.json", "{}"),
    ("mcp-auth.json", "{}"),
    ("models-store.json", "{}"),
    ("keybindings.json", "{}"),
    ("AGENTS.override.md", ""),
    ("AGENTS.md", ""),
    ("CLAUDE.md", ""),
    ("SYSTEM.md", ""),
    ("APPEND_SYSTEM.md", ""),
];

/// The placeholder folders of `pi` in `konfig`, in the order they are made.
const PI_PLATZHALTER_ORDNER: [&str; 8] = [
    "bin",
    "extensions",
    "git",
    "npm",
    "prompts",
    "sessions",
    "skills",
    "themes",
];

/// The entries a valid `pi` start makes, in order: `konfig` with lock folders, its two files, the files of the protection of
/// Bun, the placeholder folders and the placeholder files.
fn pi_dateien_soll() -> Vec<String> {
    let mut v = vec![
        format!("sitzungsordner {SITZUNG_T}"),
        format!("konfig {KONFIG_T} {AC_SID}"),
        format!(r"leser {KONFIG_T}\models.json {AC_SID} {}", anbieter_soll()),
        format!(r"leser {KONFIG_T}\mcp.json {AC_SID} {}", mcp_soll()),
        format!(r"leser {KONFIG_T}\bunfig.toml {AC_SID} {BUNFIG}"),
        format!(r"leser {KONFIG_T}\tsconfig.json {AC_SID} {{}}"),
    ];
    v.extend(PI_PLATZHALTER_ORDNER.map(|o| format!(r"leser {KONFIG_T}\{o} {AC_SID} ordner")));
    v.extend(PI_PLATZHALTER.map(|(n, inhalt)| format!(r"leser {KONFIG_T}\{n} {AC_SID} {inhalt}")));
    v
}

/// The paths a valid `pi` start makes, in order, the session folder first.
fn pi_teile_soll() -> Vec<String> {
    let mut v = vec![SITZUNG_T.to_owned(), KONFIG_T.to_owned()];
    v.extend(
        ["models.json", "mcp.json", "bunfig.toml", "tsconfig.json"]
            .iter()
            .chain(PI_PLATZHALTER_ORDNER.iter())
            .chain(PI_PLATZHALTER.iter().map(|(n, _)| n))
            .map(|n| format!(r"{KONFIG_T}\{n}")),
    );
    v
}

/// The removals after a `pi` start that made its first `gemacht` paths ([`pi_teile_soll`]): those backwards, then the tree of
/// the session folder, each after `n` entries of [`Attrappe::sitzung`].
fn pi_raeumen_nach(gemacht: usize, n: usize) -> Vec<String> {
    let mut v: Vec<String> = pi_teile_soll()[..gemacht]
        .iter()
        .rev()
        .map(|p| format!("entfernen {p} nach {n}"))
        .collect();
    v.push(format!("baum {SITZUNG_T} nach {n}"));
    v
}

/// The removals of everything a `pi` start made, backwards, then the tree, each after `n` entries of [`Attrappe::sitzung`].
fn pi_raeumen_soll(n: usize) -> Vec<String> {
    pi_raeumen_nach(pi_teile_soll().len(), n)
}

/// The checks of a valid `pi` start in step 8: the search tool, the gate program, the shell, its preloader and the recall shell,
/// then, once the files exist, the `bunfig.toml`.
fn pi_pruefungen_soll() -> Vec<String> {
    vec![
        format!("programm {SUCH_MCP}"),
        format!("programm {GATE}"),
        format!("programm {HUELLE}"),
        format!("summe {HUELLE}"),
        format!("programm {VORLADER}"),
        format!("summe {VORLADER}"),
        format!("programm {RECALL}"),
        format!("summe {RECALL}"),
        format!(r"summe {KONFIG_T}\bunfig.toml"),
    ]
}

/// The line of the starter of a `pi` start.
fn pi_starter(s: &Attrappe) -> String {
    s.sitzung()
        .into_iter()
        .find(|z| z.starts_with("starter "))
        .expect("a starter")
}

/// A valid `pi` start under Windows: after the gate checks, its provider file and its MCP file in
/// `<sitzungen>\<sitzung>\konfig`, each with the app container as its only reader; the grants once more with that folder; the
/// argv with the options of the gate, the recall shell, `--no-skills` and (version 1) `--no-session`; `PI_CODING_AGENT_DIR` on the folder;
/// after the end of the starter everything made is removed, backwards.
/// B6: pi looks for `rg.exe` and `fd.exe` in `<agent-dir>\bin` before `PATH`, and reads `shellPath` from
/// `<agent-dir>\settings.json`. Under Windows the agent folder is `konfig`, which the start makes with the container as a reader
/// that may make folders in it (the lock folders of `pi`, `konfig_anlegen`). The start makes `bin` as an empty folder and
/// `settings.json` as `{}` first, each with the container as its only reader, so neither the agent nor `pi` can make or change
/// them. Counter probe: `opencode` makes its `konfig` read-only, without lock folders.
#[test]
fn the_bin_folder_of_pi_lies_in_its_read_only_konfig() {
    let s = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let starter = pi_starter(&s);
    let agent = format!("PI_CODING_AGENT_DIR={KONFIG_T}");
    assert!(
        starter
            .split(" mit ")
            .nth(1)
            .is_some_and(|u| u.split(";;").any(|v| v == agent)),
        "{starter}"
    );
    let dateien = s.dateien();
    assert!(
        dateien.contains(&format!("konfig {KONFIG_T} {AC_SID}")),
        "{dateien:?}"
    );
    for soll in [
        format!(r"leser {KONFIG_T}\bin {AC_SID} ordner"),
        format!(r"leser {KONFIG_T}\settings.json {AC_SID} {{}}"),
    ] {
        assert!(dateien.contains(&soll), "{soll}: {dateien:?}");
    }
    let in_konfig: Vec<&String> = dateien
        .iter()
        .filter(|d| d.starts_with(&format!(r"leser {KONFIG_T}\")))
        .collect();
    assert_eq!(in_konfig.len(), 23, "{in_konfig:?}");
    let o = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&o, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let d = o.dateien();
    assert!(
        d.contains(&format!("leser {KONFIG_T} {AC_SID} ordner"))
            && !d.iter().any(|z| z.starts_with("konfig ")),
        "{d:?}"
    );
}

/// A command in `auth.json` (`"!befehl"`) runs at the start of `pi`. The agent finds no file there to write it into: `auth.json`
/// exists before the starter as `{}`, read only for the container, in the folder whose list lets the container make subfolders
/// and nothing else; the grants of step 8 name that folder only as a program folder (read and run, before the starter), and
/// `pi` runs with `--no-session`. Counter probe: when the read-only `auth.json` cannot be made, no starter follows.
#[test]
fn an_agent_finds_no_writable_auth_json_for_a_command() {
    let s = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let dateien = s.dateien();
    let auth = format!(r"leser {KONFIG_T}\auth.json {AC_SID} {{}}");
    let konfig = format!("konfig {KONFIG_T} {AC_SID}");
    let i = dateien.iter().position(|d| *d == auth).expect("auth.json");
    let k = dateien.iter().position(|d| *d == konfig).expect("konfig");
    assert!(k < i, "{dateien:?}");
    assert!(
        !dateien
            .iter()
            .any(|d| d.contains(r"\auth.json") && *d != auth && !d.starts_with("entfernen ")),
        "{dateien:?}"
    );
    let sitzung = s.sitzung();
    let freigaben = sitzung
        .iter()
        .position(|z| *z == freigaben_ruf_konfig())
        .expect("grants of pi");
    let starter = sitzung
        .iter()
        .position(|z| z.starts_with("starter "))
        .expect("a starter");
    assert!(freigaben < starter, "{sitzung:?}");
    assert!(pi_starter(&s).contains(" --no-session "), "{sitzung:?}");
    let ohne = Attrappe {
        leser_fehlt: Some(format!(r"{KONFIG_T}\auth.json")),
        ..Attrappe::bis_zum_starter(&pi())
    };
    assert_eq!(lauf(&ohne, &os(&[START]), ["PATH"]), Fehler::Intern);
    assert!(
        !ohne.sitzung().iter().any(|z| z.starts_with("starter ")),
        "{:?}",
        ohne.sitzung()
    );
}

/// `konfig` is a folder of the person in its own profile, not of the installation: the second grants of step 8 pass it as a
/// reading folder, written like the work folder, and never among the program folders, which step 6d only checks; checked
/// there, the start of `pi` under Windows would end with 69, since nothing writes RX on `konfig` or `(RA,S)` on its parents.
/// Decision of the orchestrator, 11.12.2026.
#[test]
fn the_second_grants_pass_konfig_as_a_reading_folder_and_never_as_a_program_folder() {
    let s = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let freigaben: Vec<String> = s
        .sitzung()
        .into_iter()
        .filter(|z| z.starts_with("freigaben "))
        .collect();
    assert_eq!(
        freigaben,
        [
            format!("freigaben {AC_SID} {ARBEIT} {ARBEIT_PROGRAMM} ordner=offen"),
            format!("freigaben {AC_SID} {ARBEIT} {ARBEIT_PROGRAMM} lesen={KONFIG_T} ordner=zu"),
        ]
    );
    assert!(
        !freigaben
            .iter()
            .any(|z| z.contains(&format!("|{KONFIG_T}"))),
        "{freigaben:?}"
    );
}

#[test]
fn pi_gets_its_files_read_only_outside_the_container_and_the_options_of_the_gate() {
    let s = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert_eq!(s.pruefungen.borrow().clone(), pi_pruefungen_soll());
    let sitzung = s.sitzung();
    assert_eq!(
        sitzung[..6],
        [
            freigaben_ruf(ARBEIT_PROGRAMM),
            format!("fenster {AC_SID}"),
            such_ruf(),
            modellweg_ruf(),
            format!("plaetze {AC_SID}"),
            freigaben_ruf_konfig(),
        ],
        "{sitzung:?}"
    );
    assert!(sitzung[6].starts_with("starter "), "{sitzung:?}");
    assert_eq!(sitzung[7], "warten");
    let mut soll = pi_dateien_soll();
    soll.push(marke_soll());
    soll.extend(pi_raeumen_soll(8));
    assert_eq!(s.dateien(), soll);
    // the one-time value of the mark goes into the channel of the starter, never into its argv or environment, and no request
    // goes to the service after step 6d
    assert_eq!(*s.kanal.borrow(), [Some("a".repeat(32))]);
    let ohne_marke = pi_starter(&s);
    assert!(
        !ohne_marke.contains("WB_GATE") && !ohne_marke.contains(&"a".repeat(32)),
        "{ohne_marke}"
    );
    assert!(
        !s.steuer.borrow().iter().any(|z| z.contains("lauf_ende")),
        "{:?}",
        s.steuer.borrow()
    );
    let starter = pi_starter(&s);
    assert!(
        starter.contains(&format!(
            r" -- C:\Programme\lib\bun\bun.exe --no-install --config={KONFIG_T}\bunfig.toml --tsconfig-override={KONFIG_T}\tsconfig.json --no-env-file C:\Programme\Werkbank\pi\cli.js --no-extensions -e {HUELLE} -e {RECALL} -e builtin:mcp --no-approve --no-skills --no-session --provider wb-lokal --model qwen3:8b in "
        )),
        "{starter}"
    );
    assert!(
        starter.contains(&format!(";;PI_CODING_AGENT_DIR={KONFIG_T};;")),
        "{starter}"
    );
    assert!(starter.contains(";;PI_OFFLINE=1;;"), "{starter}");
    assert!(starter.contains(";;PI_TELEMETRY=0;;"), "{starter}");
    // the last variable of the list has no `;;` after it: compare the entry itself
    let xdg = format!("XDG_CONFIG_HOME={KONFIG_T}");
    assert!(
        starter
            .split(" mit ")
            .nth(1)
            .is_some_and(|u| u.split(";;").any(|v| v == xdg)),
        "{starter}"
    );
    // B10: the ticket stands in the environment, never in a file
    assert!(
        starter.contains(&format!("OPENAI_API_KEY={}", schein())),
        "{starter}"
    );
    for d in s.dateien() {
        assert!(!d.contains("wbs_"), "{d}");
    }
    let mcp: serde_json::Value = serde_json::from_str(&mcp_soll()).expect("JSON");
    assert_eq!(
        mcp,
        serde_json::json!({"mcpServers": {"such-mcp": {"command": SUCH_MCP, "args": ["--socket", pipe_soll()], "exposure": "direct"}}})
    );
}

/// The gate of `pi`: without the gate program, the shell or its preloader, or with another sha256 of one of these two, the start
/// ends in step 8 with 69 `lauf.harness_fehlt` before the places and before any file; both helpers end.
#[test]
fn pi_without_its_gate_ends_as_harness_missing_before_any_file() {
    let faelle: [Fall<'_>; 7] = [
        ("gate", &|s| s.fehlt.push(GATE.to_owned())),
        ("huelle", &|s| s.fehlt.push(HUELLE.to_owned())),
        ("vorlader", &|s| s.fehlt.push(VORLADER.to_owned())),
        ("summe des vorladers fehlt", &|s| {
            s.summen.remove(VORLADER);
        }),
        ("summe des vorladers anders", &|s| {
            s.summen.insert(
                VORLADER.to_owned(),
                crate::gate::PI_HUELLE_SHA256.to_owned(),
            );
        }),
        ("summe fehlt", &|s| {
            s.summen.remove(HUELLE);
        }),
        ("summe anders", &|s| {
            s.summen.insert(HUELLE.to_owned(), "0".repeat(64));
        }),
    ];
    for (name, anpassen) in faelle {
        let mut s = Attrappe::bis_zum_starter(&pi());
        anpassen(&mut s);
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::HarnessFehlt, "{name}");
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
            "{name}"
        );
        assert_eq!(s.dateien(), Vec::<String>::new(), "{name}");
    }
}

/// The `bunfig.toml` is read back after it was made (addendum "Kanal der Marke", section 9 point 7): with another content, the empty
/// file of before, or unreadable, the start ends with 69 `lauf.harness_fehlt`, removes what it made and starts no starter.
#[test]
fn pi_with_another_bunfig_ends_as_harness_missing_and_removes_its_files() {
    let pfad = format!(r"{KONFIG_T}\bunfig.toml");
    for (name, summe) in [
        ("fehlt", None),
        ("leer", Some(formate::kette::sha256_hex(b""))),
        (
            "anderer Vorlader",
            Some(formate::kette::sha256_hex(b"preload = [\"C:/w/x.cjs\"]\n")),
        ),
    ] {
        let mut s = Attrappe::bis_zum_starter(&pi());
        match summe {
            Some(x) => s.summen.insert(pfad.clone(), x),
            None => s.summen.remove(&pfad),
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, Fehler::HarnessFehlt, "{name}");
        assert_eq!(
            s.dateien(),
            mit(pi_dateien_soll(), &pi_raeumen_soll(6)),
            "{name}"
        );
        assert_eq!(s.kanal.borrow().len(), 0, "{name}");
    }
}

/// Only `pi` gets a channel: the start of `opencode` hands the starter no value.
#[test]
fn opencode_gets_no_channel_of_the_mark() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert_eq!(*s.kanal.borrow(), [None]);
}

/// The recall shell is fail-safe: missing, without a sum or with another sha256, the start runs without `-e <recall>`.
#[test]
fn pi_without_a_good_recall_shell_runs_without_it() {
    let faelle: [Fall<'_>; 3] = [
        ("fehlt", &|s| s.fehlt.push(RECALL.to_owned())),
        ("summe fehlt", &|s| {
            s.summen.remove(RECALL);
        }),
        ("summe anders", &|s| {
            s.summen
                .insert(RECALL.to_owned(), crate::gate::PI_HUELLE_SHA256.to_owned());
        }),
    ];
    for (name, anpassen) in faelle {
        let mut s = Attrappe::bis_zum_starter(&pi());
        anpassen(&mut s);
        assert_eq!(
            super::lauf(&s, &os(&[START]), ["PATH"]),
            Ende::Agent(0),
            "{name}"
        );
        let starter = pi_starter(&s);
        assert!(!starter.contains(RECALL), "{name}: {starter}");
        assert!(
            starter.contains(&format!(" -e {HUELLE} -e builtin:mcp --no-approve ")),
            "{name}: {starter}"
        );
    }
}

/// The session folder: an entry there ends with 73 `lauf.sitzung_belegt` and removes nothing (the entry is not of this
/// start); a redirected folder ends with 69 `lauf.einschluss_fehlt`, every other fault with 70 `lauf.intern`. No starter
/// starts, both helpers end.
#[test]
fn pi_refuses_a_session_folder_that_stands_or_is_redirected() {
    use super::sitzung::Anlage;
    for (anlage, soll) in [
        (Anlage::Besteht, Fehler::SitzungBelegt),
        (Anlage::Umgelenkt, Fehler::EinschlussFehlt),
        (Anlage::Fehler, Fehler::Intern),
    ] {
        let s = Attrappe {
            anlage,
            ..Attrappe::bis_zum_starter(&pi())
        };
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        assert_eq!(f, soll, "{anlage:?}");
        assert_eq!(
            s.dateien(),
            [format!("sitzungsordner {SITZUNG_T}")],
            "{anlage:?}"
        );
        let sitzung = s.sitzung();
        assert!(
            !sitzung.iter().any(|z| z.starts_with("starter ")),
            "{sitzung:?}"
        );
        assert_eq!(
            sitzung[sitzung.len() - 2..],
            [format!("{MODELLWEG} zu"), format!("{RANGKERN} zu")]
        );
        assert_eq!(
            s.spur().last().cloned(),
            Some(format!("zeile {}", crate::meldezeile::zeile(&soll)))
        );
    }
}

/// A fault after the session folder exists removes what this start made, backwards, before the helpers end: a file or folder
/// that cannot be made (70 `lauf.intern`) and the grants with the folder of the files (69 `lauf.einschluss_fehlt`).
#[test]
fn a_fault_after_the_session_folder_removes_what_the_start_made() {
    let dateien = pi_dateien_soll();
    let raeumen = pi_raeumen_soll(6);
    // every path of a `pi` start, each the one that fails: the ones before it are removed, then the tree
    for (n, pfad) in pi_teile_soll().into_iter().enumerate().skip(1) {
        let s = Attrappe {
            leser_fehlt: Some(pfad.clone()),
            ..Attrappe::bis_zum_starter(&pi())
        };
        let f = lauf(&s, &os(&[START]), ["PATH"]);
        assert_eq!(f, Fehler::Intern, "{pfad}");
        let soll = mit(dateien[..=n].to_vec(), &pi_raeumen_nach(n, 5));
        assert_eq!(s.dateien(), soll, "{pfad}");
    }
    let s = Attrappe {
        konfig_freigabe: false,
        ..Attrappe::bis_zum_starter(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(s.dateien(), mit(dateien, &raeumen));
    let sitzung = s.sitzung();
    assert_eq!(
        sitzung[sitzung.len() - 3..],
        [
            freigaben_ruf_konfig(),
            format!("{MODELLWEG} zu"),
            format!("{RANGKERN} zu"),
        ]
    );
}

/// Without the mark of loading of its shell within 10 s, the start asks the platform service to end the run, ends the starter,
/// waits for it and ends with 69 `lauf.harness_fehlt`; the service gets this line and never `laeuft`. The files of `pi` stay with
/// a line on standard error: no answer of the service says that the job of the run is empty.
#[test]
fn pi_without_its_mark_ends_the_run_at_the_service_and_the_start_with_69() {
    let s = Attrappe {
        marke_da: false,
        ..Attrappe::bis_zum_starter(&pi())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::HarnessFehlt);
    let mut soll = pi_dateien_soll();
    soll.push(marke_soll());
    soll.push("starter beenden".to_owned());
    soll.push(format!("rest {SITZUNG_T} nach 8"));
    assert_eq!(s.dateien(), soll);
    let sitzung = s.sitzung();
    assert!(sitzung[6].starts_with("starter "), "{sitzung:?}");
    assert_eq!(sitzung[7], "warten");
    assert_eq!(
        s.steuer.borrow().last().map(String::as_str),
        Some(r#"anfrage {"op":"lauf_ende","sitzung":"s-1"}"#)
    );
    let zeilen: Vec<String> = s
        .spur()
        .into_iter()
        .filter(|z| z.starts_with("zeile "))
        .collect();
    assert_eq!(zeilen, ["zeile 69 lauf.harness_fehlt\n"]);
}

/// The mark needs randomness of its own form: without it the start of `pi` ends with 69 `lauf.einschluss_fehlt` before any
/// file; the other harnesses have no mark.
#[test]
fn the_mark_of_pi_needs_its_randomness_and_lies_in_the_temp_folder_of_the_container() {
    use super::sitzung::pi_marke;
    let wert = "0123456789abcdef0123456789abcdef";
    assert_eq!(
        pi_marke("pi", Some(wert), AC_ORDNER, "s-1"),
        Ok(Some(super::uebergabe::Marke {
            pfad: format!(r"{AC_ORDNER}\Temp\wb-gate-{wert}"),
            wert: wert.to_owned(),
            sitzung: "s-1".to_owned(),
        }))
    );
    for w in [
        None,
        Some(""),
        Some("0123456789ABCDEF0123456789abcdef"),
        Some(&wert[1..]),
        Some(r"..\0123456789abcdef0123456789ab"),
    ] {
        assert_eq!(
            pi_marke("pi", w, AC_ORDNER, "s-1"),
            Err(Fehler::EinschlussFehlt),
            "{w:?}"
        );
    }
    for h in ["opencode", "copilot", "claude"] {
        assert_eq!(pi_marke(h, None, AC_ORDNER, "s-1"), Ok(None), "{h}");
    }
}

/// After the end of the starter the files of `pi` go only when no process of the job of the run can live any more: after a code
/// other than 125, which the starter gives only after the answer `leer` of the platform service (no process left). After 125 (a
/// process of the container may still live) and for a starter without a code, nothing is removed and one line names the session
/// folder that stays; the end of the start is that of the starter. Counter probe: the same start with the codes 0, 1, 124 and
/// 126 removes everything.
#[test]
fn the_files_of_pi_stay_while_a_process_of_the_job_may_live() {
    for (code, soll_ende) in [
        (Some(125), Ende::Agent(125)),
        (None, Ende::Fehler(Fehler::Intern)),
    ] {
        let s = Attrappe {
            code,
            ..Attrappe::bis_zum_starter(&pi())
        };
        assert_eq!(
            super::lauf(&s, &os(&[START]), ["PATH"]),
            soll_ende,
            "{code:?}"
        );
        let mut soll = pi_dateien_soll();
        soll.push(marke_soll());
        soll.push(format!("rest {SITZUNG_T} nach 8"));
        assert_eq!(s.dateien(), soll, "{code:?}");
    }
    for code in [0, 1, 124, 126] {
        let s = Attrappe {
            code: Some(code),
            ..Attrappe::bis_zum_starter(&pi())
        };
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(code));
        let mut soll = pi_dateien_soll();
        soll.push(marke_soll());
        soll.extend(pi_raeumen_soll(8));
        assert_eq!(s.dateien(), soll, "{code}");
    }
    assert_eq!(super::uebergabe::STARTER_EINSCHLUSS, 125);
}

/// A removal of the session folder that fails (the container gave a folder of its own a list without the person) changes no
/// code, and one line names the session folder that stays.
#[test]
fn a_failed_removal_of_the_session_folder_is_reported() {
    let s = Attrappe {
        baum_weg: false,
        ..Attrappe::bis_zum_starter(&pi())
    };
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let mut soll = pi_dateien_soll();
    soll.push(marke_soll());
    soll.extend(pi_raeumen_soll(8));
    soll.push(format!("rest {SITZUNG_T} nach 8"));
    assert_eq!(s.dateien(), soll);
    assert_eq!(
        super::sitzung::rest_zeile(Path::new(SITZUNG_T)),
        format!("lauf: session folder stays: {SITZUNG_T}\n")
    );
}

/// The folder of the sessions of the test, the parent of [`SITZUNG_T`].
const SITZUNGEN_T: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\sitzungen";

/// The lines of [`Attrappe::dateien`] without their ` nach <n>`, for cases where the number of calls before does not count.
fn ohne_nach(v: Vec<String>) -> Vec<String> {
    v.into_iter()
        .map(|z| z.split(" nach ").next().unwrap_or_default().to_owned())
        .collect()
}

/// The hold file (decision of the orchestrator, 13.12.2026): a start of `pi` or `opencode` makes `lauf.halt` in its session
/// folder right after the folder and before anything else, after the match of the folders below `sitzungen`. Without it the
/// start ends with 70 `lauf.intern` before the starter, and the session folder goes again (fail closed: a hard end would leave a
/// folder no later start may remove).
#[test]
fn the_session_folder_gets_its_hold_file_first() {
    use super::sitzung::HALTEDATEI;
    for text in [pi(), opencode()] {
        let s = Attrappe::bis_zum_starter(&text);
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        assert_eq!(
            *s.abgleich.borrow(),
            [
                format!("namen {SITZUNGEN_T}"),
                format!(r"halter {SITZUNG_T}\{HALTEDATEI}")
            ]
        );
        let s = Attrappe {
            halter_fehlt: true,
            ..Attrappe::bis_zum_starter(&text)
        };
        assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::Intern);
        assert_eq!(
            ohne_nach(s.dateien()),
            [
                format!("sitzungsordner {SITZUNG_T}"),
                format!("entfernen {SITZUNG_T}"),
                format!("baum {SITZUNG_T}"),
            ]
        );
        assert!(!s.sitzung().iter().any(|z| z.starts_with("starter ")));
    }
}

/// The match at each start (decision of the orchestrator, 13.12.2026; in the VM on 13.12.2026 the session folder of a hard end of
/// `lauf` stayed): the session folders `s-1` and `s-7` of ended starts (their hold files open with no sharing, `Tot`) go with
/// all below them before the new folder is made, and the start runs. Counter probes: held folders (`Belegt`) are starts that
/// run; the start ends with 73 and removes nothing. An unclear state (`Unklar`) removes nothing either and names each folder on
/// standard error. Without the match (the stand before) the first start ends with 73 as well. The stand-in has no conversation:
/// in the product a second start of the same name still ends with 73 in step 5d.6, since the conversation of the ended start
/// stays for a continuation and the match never removes it.
#[test]
fn a_session_folder_of_a_hard_end_goes_at_the_next_start() {
    use super::sitzung::Haltezustand;
    let alte = |t| BTreeMap::from([("s-1".to_owned(), t), ("s-7".to_owned(), t)]);
    let s7 = format!(r"{SITZUNGEN_T}\s-7");
    for text in [pi(), opencode()] {
        let s = Attrappe {
            alte: alte(Haltezustand::Tot),
            ..Attrappe::bis_zum_starter(&text)
        };
        assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
        let dateien = ohne_nach(s.dateien());
        assert_eq!(
            dateien[..5],
            [
                format!("entfernen {SITZUNG_T}"),
                format!("baum {SITZUNG_T}"),
                format!("entfernen {s7}"),
                format!("baum {s7}"),
                format!("sitzungsordner {SITZUNG_T}"),
            ]
        );
        assert!(
            dateien[5..].iter().all(|z| !z.starts_with("rest ")),
            "{dateien:?}"
        );
    }
    let s = Attrappe {
        alte: alte(Haltezustand::Belegt),
        ..Attrappe::bis_zum_starter(&pi())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::SitzungBelegt);
    assert_eq!(s.dateien(), [format!("sitzungsordner {SITZUNG_T}")]);
    let s = Attrappe {
        alte: alte(Haltezustand::Unklar),
        ..Attrappe::bis_zum_starter(&pi())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::SitzungBelegt);
    assert_eq!(
        ohne_nach(s.dateien()),
        [
            format!("rest {SITZUNG_T}"),
            format!("rest {s7}"),
            format!("sitzungsordner {SITZUNG_T}"),
        ]
    );
}

/// The match comes first in step 8 (decision of the orchestrator, 13.12.2026; in the VM on 13.12.2026 a start refused at
/// `8.opencode_cache` left the folder of an ended start): a start refused by a check of step 8 still removes the session folder
/// `s-7` of an ended start, before the check. Cases: `opencode` with a full bin of its cache (69, `8.opencode_cache`), `pi`
/// without its search tool (69, the first check of step 8). The match runs before the check, so its calls come first.
#[test]
fn a_start_refused_in_step_8_still_clears_the_folders_of_ended_starts() {
    use super::sitzung::Haltezustand;
    let s7 = format!(r"{SITZUNGEN_T}\s-7");
    let alte = || BTreeMap::from([("s-7".to_owned(), Haltezustand::Tot)]);
    let cache = Attrappe {
        alte: alte(),
        cache_bin_leer: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let such = Attrappe {
        alte: alte(),
        such_mcp: false,
        ..Attrappe::bis_zum_starter(&pi())
    };
    for (s, fehler) in [
        (&cache, Fehler::EinschlussFehlt),
        (&such, Fehler::HarnessFehlt),
    ] {
        assert_eq!(lauf(s, &os(&[START]), ["PATH"]), fehler);
        assert_eq!(
            ohne_nach(s.dateien()),
            [format!("entfernen {s7}"), format!("baum {s7}")]
        );
        assert!(!s.sitzung().iter().any(|z| z.starts_with("starter ")));
    }
}

/// The match takes only names with the form of a session: the folder of an exit (`s-4+ausgang`), a name with a capital and a
/// name with a dot first are never checked, whatever their state. Of the sessions, the held `s-2` stays without a line, the
/// unclear `s-3` stays with one, the ended `s-6` goes; then the start of `s-1` runs.
#[test]
fn the_match_takes_only_folders_of_sessions() {
    use super::sitzung::{HALTEDATEI, Haltezustand};
    let s = Attrappe {
        alte: BTreeMap::from(
            [
                (".x", Haltezustand::Tot),
                ("S-5", Haltezustand::Tot),
                ("s-2", Haltezustand::Belegt),
                ("s-3", Haltezustand::Unklar),
                ("s-4+ausgang", Haltezustand::Tot),
                ("s-6", Haltezustand::Tot),
            ]
            .map(|(n, t)| (n.to_owned(), t)),
        ),
        ..Attrappe::bis_zum_starter(&pi())
    };
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let ordner = |n: &str| format!(r"{SITZUNGEN_T}\{n}");
    assert_eq!(
        ohne_nach(s.dateien())[..4],
        [
            format!("rest {}", ordner("s-3")),
            format!("entfernen {}", ordner("s-6")),
            format!("baum {}", ordner("s-6")),
            format!("sitzungsordner {SITZUNG_T}"),
        ]
    );
    assert_eq!(
        s.abgleich.borrow()[..4],
        [
            format!("namen {SITZUNGEN_T}"),
            format!(r"pruefen {}\{HALTEDATEI}", ordner("s-2")),
            format!(r"pruefen {}\{HALTEDATEI}", ordner("s-3")),
            format!(r"pruefen {}\{HALTEDATEI}", ordner("s-6")),
        ]
    );
}

/// The form of a session name in the match: lower-case letters and digits first, then also `.`, `_` and `-`, at most 64 bytes.
#[test]
fn the_form_of_a_session_name() {
    use super::sitzung::sitzungsname;
    let lang = "a".repeat(64);
    for gut in ["s-1", "a", "0.x_y-z", lang.as_str()] {
        assert!(sitzungsname(gut), "{gut}");
    }
    let zu_lang = "a".repeat(65);
    for schlecht in [
        "",
        ".x",
        "-x",
        "_x",
        "S-1",
        "s-4+ausgang",
        "s 1",
        "s\\1",
        "ä",
        zu_lang.as_str(),
    ] {
        assert!(!sitzungsname(schlecht), "{schlecht}");
    }
}

/// [`super::sitzung::raeumen`] closes the hold of the session folder first, so the hold file can go with the folder.
#[test]
fn raeumen_closes_the_hold_of_the_session_folder() {
    let s = Attrappe::bis_zum_starter(&pi());
    let h = super::sitzung::Harnessordner {
        konfig: KONFIG_T.to_owned(),
        teile: vec![SITZUNG_T.to_owned()],
        halter: RefCell::new(Some(super::sitzung::Haltegriff::attrappe())),
        gespraech: Vec::new(),
    };
    super::sitzung::raeumen(&s, &h);
    assert!(h.halter.borrow().is_none());
    assert_eq!(
        ohne_nach(s.dateien()),
        [
            format!("entfernen {SITZUNG_T}"),
            format!("baum {SITZUNG_T}")
        ]
    );
}

/// A starter that does not come into being: 69 `lauf.harness_fehlt`, and the files of `pi` go after it.
#[test]
fn the_files_of_pi_go_also_when_the_starter_does_not_come_into_being() {
    let s = Attrappe {
        starter: false,
        ..Attrappe::bis_zum_starter(&pi())
    };
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::HarnessFehlt);
    assert_eq!(s.dateien(), mit(pi_dateien_soll(), &pi_raeumen_soll(7)));
}

/// The entries a valid `opencode` start makes, in order: the session folder, `konfig`, and in it the empty `cache`, the folder
/// of configuration of opencode with an empty `node_modules`, the lock file and an empty `.gitignore`, each read-only for the
/// container.
fn opencode_dateien_soll() -> Vec<String> {
    vec![
        format!("sitzungsordner {SITZUNG_T}"),
        format!("leser {KONFIG_T} {AC_SID} ordner"),
        format!(r"leser {KONFIG_T}\cache {AC_SID} ordner"),
        format!(r"schreiber {KONFIG_T}\cache\opencode {AC_SID} ordner"),
        format!(r"leser {KONFIG_T}\opencode {AC_SID} ordner"),
        format!(r"leser {KONFIG_T}\opencode\node_modules {AC_SID} ordner"),
        format!(r"leser {KONFIG_T}\cache\opencode\bin {AC_SID} ordner"),
        format!(
            r"leser {KONFIG_T}\opencode\package-lock.json {AC_SID} {}",
            einschluss::OPENCODE_SPERRE_INHALT
        ),
        format!(r"leser {KONFIG_T}\opencode\.gitignore {AC_SID} "),
    ]
}

/// The removals of everything an `opencode` start made, backwards, then the tree of the session folder, each after `n` entries
/// of [`Attrappe::sitzung`].
fn opencode_raeumen_soll(n: usize) -> Vec<String> {
    [
        format!(r"{KONFIG_T}\opencode\.gitignore"),
        format!(r"{KONFIG_T}\opencode\package-lock.json"),
        format!(r"{KONFIG_T}\cache\opencode\bin"),
        format!(r"{KONFIG_T}\opencode\node_modules"),
        format!(r"{KONFIG_T}\opencode"),
        format!(r"{KONFIG_T}\cache\opencode"),
        format!(r"{KONFIG_T}\cache"),
        KONFIG_T.to_owned(),
        SITZUNG_T.to_owned(),
    ]
    .map(|p| format!("entfernen {p} nach {n}"))
    .into_iter()
    .chain([format!("baum {SITZUNG_T} nach {n}")])
    .collect()
}

/// opencode under Windows: its folder of configuration in `konfig`, with `XDG_CONFIG_HOME` on it. A fault while making an
/// entry ends with 70 `lauf.intern` before the starter and removes what was made; a session folder that stands ends with 73.
#[test]
fn opencode_gets_its_folder_of_configuration_read_only_outside_the_container() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let starter = s
        .sitzung()
        .into_iter()
        .find(|z| z.starts_with("starter "))
        .expect("a starter");
    // the last variable of the list has no `;;` after it: compare the entry itself
    let xdg = format!("XDG_CONFIG_HOME={KONFIG_T}");
    assert!(
        starter
            .split(" mit ")
            .nth(1)
            .is_some_and(|u| u.split(";;").any(|v| v == xdg)),
        "{starter}"
    );
    let dateien = opencode_dateien_soll();
    for n in 1..dateien.len() {
        let pfad = dateien[n]
            .strip_prefix("leser ")
            .or_else(|| dateien[n].strip_prefix("schreiber "))
            .and_then(|z| z.split_once(&format!(" {AC_SID} ")))
            .map(|(p, _)| p.to_owned())
            .expect("an entry");
        let s = Attrappe {
            leser_fehlt: Some(pfad.clone()),
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::Intern, "{pfad}");
        // the last `n` removals of the entries, then the tree
        let raeumen = opencode_raeumen_soll(5);
        let soll = mit(dateien[..=n].to_vec(), &raeumen[raeumen.len() - 1 - n..]);
        assert_eq!(s.dateien(), soll, "{pfad}");
        assert!(!s.sitzung().iter().any(|z| z.starts_with("starter ")));
    }
    let s = Attrappe {
        anlage: super::sitzung::Anlage::Besteht,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::SitzungBelegt);
    assert_eq!(s.dateien(), [format!("sitzungsordner {SITZUNG_T}")]);
}

/// The cache of opencode under Windows (decision of the orchestrator, 13.12.2026; in the VM on 13.12.2026 opencode ended at once
/// with `EPERM` on `mkdir <konfig>\cache\opencode` when all of `cache` was read-only): the start makes `cache` read-only, then
/// `cache\opencode` as a folder the container writes in, then `cache\opencode\bin` as an empty read-only placeholder in that,
/// in this order, and `XDG_CACHE_HOME` stays on `cache`. Before 13.12.2026 there was neither the writer nor `bin`.
#[test]
fn the_cache_of_opencode_is_writable_with_an_empty_read_only_bin() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    let dateien = s.dateien();
    let stelle = |z: &str| dateien.iter().position(|d| d == z);
    let cache = stelle(&format!(r"leser {KONFIG_T}\cache {AC_SID} ordner")).expect("cache");
    let schreiber = stelle(&format!(
        r"schreiber {KONFIG_T}\cache\opencode {AC_SID} ordner"
    ))
    .expect("the writer folder of the cache");
    let bin = stelle(&format!(
        r"leser {KONFIG_T}\cache\opencode\bin {AC_SID} ordner"
    ))
    .expect("the empty read-only bin");
    assert!(cache < schreiber && schreiber < bin, "{dateien:?}");
    assert_eq!(
        dateien
            .iter()
            .filter(|d| d.starts_with("schreiber "))
            .count(),
        1
    );
    let xdg = format!(r"XDG_CACHE_HOME={KONFIG_T}\cache");
    assert!(
        pi_starter(&s)
            .split(" mit ")
            .nth(1)
            .is_some_and(|u| u.split(";;").any(|v| v == xdg)),
        "{dateien:?}"
    );
    // pi makes no writer folder
    let p = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&p, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert!(!p.dateien().iter().any(|d| d.starts_with("schreiber ")));
}

/// The cache of opencode in the folder of the container (decision of the orchestrator, 13.12.2026): unless
/// `<folder of the container>\.cache\opencode\bin` is missing or empty, a start of `opencode` ends with 69
/// `lauf.einschluss_fehlt` (`schritt=8.opencode_cache`) after the check of the home and before the starter. Counter probe: with
/// the folder empty the start runs; `pi` and `copilot` are not checked. Before 13.12.2026 nothing checked it.
#[test]
fn a_full_bin_of_the_cache_of_opencode_in_the_container_ends_an_opencode_start() {
    let s = Attrappe {
        cache_bin_leer: false,
        ..Attrappe::bis_zum_starter(&opencode())
    };
    let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(
        f.zeile(),
        "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=8.opencode_cache)\n"
    );
    assert!(!s.sitzung().iter().any(|z| z.starts_with("starter ")));
    let bin = super::sitzung::opencode_cache_bin(AC_ORDNER);
    assert_eq!(bin, format!(r"{AC_ORDNER}\.cache\opencode\bin"));
    assert!(
        s.pruefungen.borrow().contains(&format!("leer {bin}")),
        "{:?}",
        s.pruefungen.borrow()
    );
    let gut = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&gut, &os(&[START]), ["PATH"]), Ende::Agent(0));
    for (harness, gerufen) in [("opencode", true), ("pi", false), ("copilot", false)] {
        let s = Attrappe {
            cache_bin_leer: false,
            ..Attrappe::bis_zum_starter(&opencode())
        };
        assert_eq!(
            super::sitzung::opencode_cache_pruefen(&s, harness, AC_ORDNER),
            if gerufen {
                Err(Fehler::EinschlussFehlt)
            } else {
                Ok(())
            },
            "{harness}"
        );
        assert_eq!(s.pruefungen.borrow().len(), usize::from(gerufen));
    }
}

/// `opencode` makes no file of `pi`, only its folder `konfig` with the empty `cache`
/// (`opencode_gets_an_empty_read_only_cache_in_its_konfig`), and the gate of `pi` checks nothing for the other harnesses. Since
/// 16.12.2026 (decision of the orchestrator) `opencode` checks its own gate: the gate program, its shell and the sum of the
/// shell, before any file, and the shell stands as the only plugin in `OPENCODE_CONFIG_CONTENT`. Without the gate the start ends
/// with 69 `lauf.harness_fehlt` before any file (`gate_opencode::opencode_without_its_gate_ends_as_harness_missing_before_any_file`,
/// counter probe of the plugin `gate_opencode::the_check_of_the_plugin_is_red_without_the_plugin`). alt: name
/// `opencode_makes_no_files_of_pi_and_checks_no_gate`, "The other harnesses check no gate under Windows".
#[test]
fn opencode_makes_no_files_of_pi_and_checks_its_own_gate() {
    let s = Attrappe::bis_zum_starter(&opencode());
    assert_eq!(super::lauf(&s, &os(&[START]), ["PATH"]), Ende::Agent(0));
    for d in s.dateien() {
        assert!(
            !d.contains("models.json") && !d.contains("mcp.json") && !d.contains("bunfig.toml"),
            "{d}"
        );
    }
    for h in ["opencode", "copilot", "claude"] {
        let s = Attrappe::bis_zum_starter(&opencode());
        assert_eq!(
            super::sitzung::pi_gate_pruefen(&s, h, Path::new(KIND)),
            Ok(false),
            "{h}"
        );
        assert_eq!(s.pruefungen.borrow().len(), 0, "{h}");
    }
    // the gate of opencode: checked in its order, before any file, and the shell as the only plugin
    let pruefungen = s.pruefungen.borrow().clone();
    let soll = gate_opencode::gate_pruefungen_soll();
    let stelle = pruefungen
        .iter()
        .position(|z| *z == soll[0])
        .expect("the check of the gate");
    assert_eq!(pruefungen[stelle..stelle + soll.len()], soll[..]);
    assert!(gate_opencode::plugin_gesetzt(&opencode_konfig_im_starter(
        &s
    )));
    let f = {
        let mut ohne = Attrappe::bis_zum_starter(&opencode());
        ohne.fehlt.push(gate_opencode::HUELLE_OC.to_owned());
        let f = lauf(&ohne, &os(&[START]), ["PATH"]);
        assert_eq!(ohne.dateien(), Vec::<String>::new());
        f
    };
    assert_eq!((f.exitcode(), f.code()), (69, "lauf.harness_fehlt"));
}

// ---- The cause of exit 69 on standard error (decision of the orchestrator, 11.12.2026) ----------------------------------------

/// Every fault of exit 69 of steps 6a to 8 names its step on standard error after the unchanged text, and the error number of
/// the system where the grants give one; the line holds no path of the start. The line of the report keeps its form.
#[test]
#[allow(clippy::too_many_lines)] // one table of every step, in the order of the steps
fn every_fault_of_exit_69_names_its_step_and_no_path() {
    use super::hilfe::Ausfall;
    use crate::fehler::Schritt;
    type Ausfallzeile = (&'static str, Box<dyn Fn() -> Attrappe>, String);
    let einschluss = "lauf.einschluss_fehlt: Einschluss nicht verfuegbar";
    let faelle: Vec<Ausfallzeile> = vec![
        (
            "6a",
            Box::new(|| Attrappe {
                einschluss: None,
                ..Attrappe::neu(&pi())
            }),
            format!("{einschluss} (schritt=6a.einschlussdatei)\n"),
        ),
        (
            "6b (a)",
            Box::new(|| Attrappe {
                einschluss: Some(einschluss_text(&[r"C:\heim\anders"])),
                ..Attrappe::neu(&pi())
            }),
            format!("{einschluss} (schritt=6b.arbeitsordner)\n"),
        ),
        (
            "6b (b)",
            Box::new(|| Attrappe {
                daten: Err(crate::datenordner::DatenordnerFehler::Wurzel),
                ..Attrappe::neu(&pi())
            }),
            format!("{einschluss} (schritt=6b.datenordner)\n"),
        ),
        (
            "6c",
            Box::new(|| Attrappe {
                dienst: false,
                ..Attrappe::neu(&pi())
            }),
            format!("{einschluss} (schritt=6c.steuer)\n"),
        ),
        (
            "6d grants",
            Box::new(|| Attrappe::neu(&opencode())),
            format!("{einschluss} (schritt=6d.freigabe)\n"),
        ),
        (
            "6d grants, Os(5)",
            Box::new(|| Attrappe {
                freigaben: Err(Fehler::EinschlussFehlt.mit_ursache(Schritt::Freigabe, Some(5))),
                ..Attrappe::neu(&opencode())
            }),
            format!("{einschluss} (schritt=6d.freigabe, os=5)\n"),
        ),
        (
            "6d program folder",
            Box::new(|| Attrappe {
                freigaben: Err(Fehler::ProgrammordnerGesperrt),
                ..Attrappe::neu(&opencode())
            }),
            "lauf.programmordner_gesperrt: Programmordner fuer den Einschluss nicht freigegeben (schritt=6d.freigabe)\n"
                .to_owned(),
        ),
        (
            "6d window",
            Box::new(|| Attrappe {
                fenster: false,
                ..Attrappe::bis_zum_starter(&opencode())
            }),
            format!("{einschluss} (schritt=6d.fenster)\n"),
        ),
        (
            "7a",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&opencode());
                s.hilfen.remove(RANGKERN);
                s
            }),
            "lauf.suche_fehlt: Suche nicht startbar (schritt=7a.suche)\n".to_owned(),
        ),
        (
            "7a ready",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&opencode());
                s.hilfen
                    .insert(RANGKERN.to_owned(), Err(Ausfall::NichtBereit));
                s
            }),
            "lauf.suche_nicht_bereit: Suche nicht bereit (schritt=7a.suche)\n".to_owned(),
        ),
        (
            "7b ticket",
            Box::new(|| Attrappe {
                schein: None,
                ..Attrappe::bis_zum_starter(&opencode())
            }),
            format!("{einschluss} (schritt=7b.schein)\n"),
        ),
        (
            "7b model path",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&opencode());
                s.hilfen.insert(MODELLWEG.to_owned(), Err(Ausfall::Fehlt));
                s
            }),
            format!("{einschluss} (schritt=7b.modellweg)\n"),
        ),
        (
            "7b exit",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&copilot());
                mit_copilot(&mut s);
                s.ausgang = Some("ordner");
                s
            }),
            // the place of step 7b (contract windows-einschluss, addendum "Stelle in Schritt 7b")
            format!("{einschluss} (schritt=7b.ausgang, stelle=ordner)\n"),
        ),
        (
            "7b exit ended before its ready line",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&copilot());
                mit_copilot(&mut s);
                s.hilfen
                    .insert(MODELLWEG.to_owned(), Err(Ausfall::Beendet(75)));
                s
            }),
            // the exit code of the exit after the place (addendum "Stelle in Schritt 7b")
            format!("{einschluss} (schritt=7b.ausgang, stelle=bereit, rc=75)\n"),
        ),
        (
            "8 copy of the CA",
            Box::new(|| {
                let mut s = Attrappe::bis_zum_starter(&copilot());
                mit_copilot(&mut s);
                s.ausgang = Some("wb-ca-s-1.pem");
                s
            }),
            format!("{einschluss} (schritt=8.ca_kopie)\n"),
        ),
        (
            "8 places",
            Box::new(|| Attrappe {
                plaetze: false,
                ..Attrappe::bis_zum_starter(&opencode())
            }),
            format!("{einschluss} (schritt=8.plaetze)\n"),
        ),
        (
            "8 search tool",
            Box::new(|| Attrappe {
                such_mcp: false,
                ..Attrappe::bis_zum_starter(&opencode())
            }),
            "lauf.harness_fehlt: Harness nicht startbar (schritt=8.harness)\n".to_owned(),
        ),
        (
            "8 home of opencode",
            Box::new(|| Attrappe {
                heim_eintrag: true,
                ..Attrappe::bis_zum_starter(&opencode())
            }),
            format!("{einschluss} (schritt=8.opencode)\n"),
        ),
    ];
    for (name, attrappe, soll) in faelle {
        let s = attrappe();
        let f = lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]);
        let zeile = f.zeile();
        assert_eq!(
            (f.exitcode(), zeile.as_str()),
            (69, soll.as_str()),
            "{name}"
        );
        // no path of the start: neither a drive nor a separator of Windows, nor the start file, the working folder or the
        // folder of the container
        for pfad in [START, ARBEIT, ARBEIT_PROGRAMM, AC_ORDNER, ":\\", "\\"] {
            assert!(!zeile.contains(pfad), "{name}: {pfad} in {zeile:?}");
        }
        // the report keeps its form: exit code and code only
        assert_eq!(
            s.spur().last().cloned(),
            Some(format!("zeile 69 {}\n", f.code())),
            "{name}"
        );
    }
}

// ---- Step 8: copilot on a cloud route ---------------------------------------------------------------------------------------------

/// The program of copilot of the configuration of [`mit_copilot`].
const COPILOT_PROGRAMM: &str = r"C:\Programme\Werkbank\copilot.exe";

/// A stand-in whose configuration names a program for `copilot` as well.
fn mit_copilot(s: &mut Attrappe) {
    let text = konfig_text().replacen(
        r#""opencode":"C:\\Programme\\Werkbank\\opencode.exe"}"#,
        r#""opencode":"C:\\Programme\\Werkbank\\opencode.exe","copilot":"C:\\Programme\\Werkbank\\copilot.exe"}"#,
        1,
    );
    assert_ne!(text, konfig_text());
    s.verwaltet
        .insert(KONFIG.to_owned(), Ok(Some(text.into_bytes())));
}

/// A valid `copilot` start on a cloud route runs to the starter: 7b starts the exit with its list and its CA and removes the
/// key; step 8 writes the copy of the certificate into the folder of the container, readable by its SID, and gives copilot the
/// proxy of the exit with the ticket and that copy, and the starter the port of the exit. copilot has no MCP file and no tool
/// option; the ticket is in no argv.
#[test]
fn copilot_on_a_cloud_route_runs_through_the_exit_to_the_starter() {
    let mut s = Attrappe::bis_zum_starter(&copilot());
    mit_copilot(&mut s);
    assert_eq!(
        super::lauf(&s, &os(&["--meldung", sockel(), START]), ["PATH"]),
        Ende::Agent(0)
    );
    let sitzung = s.sitzung();
    let kopie = format!(r"{AC_ORDNER}\wb-ca-s-1.pem");
    assert!(sitzung.contains(&ausgang_ruf()), "{sitzung:?}");
    // the exit in its own folder `<sitzung>+ausgang`, never at the place of the session folder. Since 17.12.2026 copilot has its
    // session folder of step 8 at every start, with its home and its cache (finding 3 of the review of 16.12.2026,
    // `copilot_heim`); it goes after the starter. alt: "copilot has no session folder of step 8, so nothing else comes into
    // being below `sitzungen`"
    assert_ne!(SITZUNGSORDNER, SITZUNG_T);
    assert!(
        sitzung.contains(&format!("ordner {SITZUNGSORDNER}")),
        "{sitzung:?}"
    );
    assert!(
        !sitzung.contains(&format!("ordner {SITZUNG_T}")),
        "{sitzung:?}"
    );
    let dateien = s.dateien();
    let ordner = format!("sitzungsordner {SITZUNG_T}");
    let neu: Vec<&String> = dateien
        .iter()
        .filter(|z| z.starts_with("sitzungsordner "))
        .collect();
    assert_eq!(neu, [&ordner], "{dateien:?}");
    let starter_nach = sitzung
        .iter()
        .position(|z| z.starts_with("starter "))
        .expect("a starter");
    let baum = format!("baum {SITZUNG_T} nach ");
    let nach: Vec<usize> = dateien
        .iter()
        .filter_map(|z| z.strip_prefix(&baum))
        .filter_map(|n| n.parse().ok())
        .collect();
    assert_eq!(nach.len(), 1, "{dateien:?}");
    assert!(nach[0] > starter_nach, "{dateien:?}");
    // the key only in the standard input of the exit, never as a file
    assert!(!sitzung.iter().any(|z| z.contains("ca.key")), "{sitzung:?}");
    assert!(
        sitzung.contains(&format!("datei {kopie} {AC_SID} zertifikat")),
        "{sitzung:?}"
    );
    let starter = sitzung
        .iter()
        .find(|z| z.starts_with("starter "))
        .expect("a starter");
    let port = 40001;
    assert!(
        starter.starts_with(&format!(
            "starter {KIND} --starter geerbt --einschluss {AC_NAME} {} s-1 {port} -- {COPILOT_PROGRAMM} --model claude-sonnet-5.5 --reasoning-effort none --disable-builtin-mcps --excluded-tools {} in ",
            ordnerschluessel_soll(),
            super::uebergabe::COPILOT_EINGEBAUTE_WERKZEUGE.join(" ")
        )),
        "{starter}"
    );
    let (argv, umgebung) = starter.split_once(" mit ").expect("environment");
    assert!(
        !argv.contains("wbs_") && !argv.contains('@') && !argv.contains("--allow"),
        "{argv}"
    );
    let variablen: Vec<&str> = umgebung.split(";;").collect();
    assert!(
        variablen
            .contains(&format!("HTTPS_PROXY=http://wb:{}@127.0.0.1:{port}", schein()).as_str()),
        "{umgebung}"
    );
    assert!(
        variablen.contains(&format!("NODE_EXTRA_CA_CERTS={kopie}").as_str()),
        "{umgebung}"
    );
    // as under Unix: the placeholder of the crate `einschluss` (no key, the holder sets the real one) and no automatic update
    assert!(
        variablen.contains(
            &format!("COPILOT_GITHUB_TOKEN={}", einschluss::COPILOT_PLATZHALTER).as_str()
        ),
        "{umgebung}"
    );
    assert!(
        variablen.contains(&"COPILOT_AUTO_UPDATE=false"),
        "{umgebung}"
    );
    for v in &variablen {
        let name = v.split_once('=').map_or(*v, |(n, _)| n);
        assert!(
            ![
                "HTTP_PROXY",
                "ALL_PROXY",
                "WB_MODELLWEG_SCHEIN",
                "GH_TOKEN",
                "GITHUB_TOKEN"
            ]
            .contains(&name),
            "{v}"
        );
        assert_eq!(v.contains("wbs_"), name == "HTTPS_PROXY", "{v}");
    }
    // the end of the session: the helpers end, then the session folder and the copy of the CA go, and nothing comes after
    let mut ende = vec![format!("{MODELLWEG} zu"), format!("{RANGKERN} zu")];
    ende.extend(raeumen_ruf());
    ende.push(format!("loeschen {kopie}"));
    assert_eq!(sitzung[sitzung.len() - ende.len()..], ende, "{sitzung:?}");
}

/// `pi` on a cloud route never reaches the exit (contract start, table of harnesses: `pi` and `opencode` only on local routes;
/// case `anfrage-pi-cloud-route`): step 4 ends the start with 65 `start.harness_route_unvertraeglich`, in a world that would
/// reach the starter. Before it only steps 2 and 3 ran; the exit does not start, and neither its folder `<sitzung>+ausgang`,
/// nor the session folder of `pi`, nor a copy of the CA comes into being, and no helper and no starter runs. Counter probe: the
/// same start on the local route of `pi` passes step 4 in the same world and reaches the starter.
#[test]
fn pi_on_a_cloud_route_ends_in_step_4_with_65_before_the_exit_and_without_a_folder() {
    let s = Attrappe::bis_zum_starter(&start_win("pi", "qwen3:8b", "cloud-beispiel"));
    let f = lauf(&s, &os(&[START]), ["PATH"]);
    assert_eq!(f, Fehler::Start(start::Fehler::HarnessRouteUnvertraeglich));
    assert_eq!(f.exitcode(), 65);
    assert_eq!(f.code(), "start.harness_route_unvertraeglich");
    assert_eq!(s.spur(), bis_3());
    // no exit, no folder of it, no session folder of `pi`, no copy of the CA, no helper and no starter
    let sitzung = s.sitzung();
    assert!(sitzung.is_empty(), "{sitzung:?}");
    assert!(!sitzung.contains(&ausgang_ruf()), "{sitzung:?}");
    assert!(
        !sitzung
            .iter()
            .any(|z| z.contains(SITZUNGSORDNER) || z.contains(SITZUNG_T) || z.contains("wb-ca-")),
        "{sitzung:?}"
    );
    let dateien = s.dateien();
    assert!(dateien.is_empty(), "{dateien:?}");
    assert!(
        !dateien
            .iter()
            .any(|z| z.contains(SITZUNG_T) || z.contains(SITZUNGSORDNER)),
        "{dateien:?}"
    );
    // the counter probe: the local route of `pi` in the same world passes step 4 and reaches the starter
    let lokal = Attrappe::bis_zum_starter(&pi());
    assert_eq!(super::lauf(&lokal, &os(&[START]), ["PATH"]), Ende::Agent(0));
    assert!(
        lokal.sitzung().iter().any(|z| z.starts_with("starter ")),
        "{:?}",
        lokal.sitzung()
    );
}

/// When the copy of the CA cannot be written, a `copilot` start ends with 69 `lauf.einschluss_fehlt` before the starter; the
/// exit and the core end.
#[test]
fn copilot_without_its_copy_of_the_ca_ends_with_69_before_the_starter() {
    let mut s = Attrappe::bis_zum_starter(&copilot());
    mit_copilot(&mut s);
    s.ausgang = Some("wb-ca-s-1.pem");
    assert_eq!(lauf(&s, &os(&[START]), ["PATH"]), Fehler::EinschlussFehlt);
    let sitzung = s.sitzung();
    assert!(
        !sitzung.iter().any(|z| z.starts_with("starter ")),
        "{sitzung:?}"
    );
    // the exit ends, its session folder goes, then the core ends
    let mut ende = vec![format!("{MODELLWEG} zu")];
    ende.extend(raeumen_ruf());
    ende.push(format!("{RANGKERN} zu"));
    assert_eq!(sitzung[sitzung.len() - ende.len()..], ende, "{sitzung:?}");
}

// These parts stand in `faelle/` and not in `tests/`: the export takes a folder `tests` only as `crates/<crate>/tests`
// or `crates/<crate>/src/tests` (gate 1 of `publish/baue-repo.sh`). A `#[path]` here is relative to the folder of this file.
#[path = "faelle/copilot_heim.rs"]
mod copilot_heim;
#[path = "faelle/copilot_summe.rs"]
mod copilot_summe;
#[path = "faelle/copilot_werkzeuge.rs"]
mod copilot_werkzeuge;
#[path = "faelle/gate_opencode.rs"]
mod gate_opencode;
