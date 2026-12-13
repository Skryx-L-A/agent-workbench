//! Step 6b and the chain of steps 5 to 6b under Windows against a stand-in of the system: the order (a), (b), (c) and the code
//! of every refusal, "equal to a root" against "below a root", the data folders equal, below and above with their counter
//! probes, the twelve cases `aufruf-ordner-*-daten-*` of the contract, the test vector `fallregel.txt` through the folder key,
//! and the chain with its open handles.

use std::cell::{Cell, RefCell};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use einschluss::konfig_windows::{Ordner as EinschlussOrdner, OrdnerFehler, Wurzeln};
use serde_json::Value;

use super::{ArbeitsordnerSystem, Grund, unter_wurzel};
use crate::ablauf_win::{Bis6b, Orte, arbeitsordner_pruefen, schritte_5_bis_6b};
use crate::datenordner::{DatenordnerFehler, GRUND, Lage, datenordner_von};
use crate::einschlussdatei::{self, EinschlussSystem};
use crate::fehler::Fehler;
use crate::marke_win::{Ablage, MARKEN_DATEI, SPERR_DATEI};
use crate::ordnerschritte::{Eingabe, Ordner, OrdnerSystem};

const WURZEL: &str = r"C:\heim\beispiel\Projekte";
const PROJEKT: &str = r"C:\heim\beispiel\Projekte\projekt";
const PROGRAMM: &str = r"C:\heim\beispiel\Programme\harness";
const LOKAL: &str = r"C:\Users\beispiel\AppData\Local\agent-workbench";
const PROGRAMMDATEN: &str = r"C:\ProgramData\agent-workbench";

/// A stand-in for `CompareStringOrdinal` with `bIgnoreCase` TRUE: ASCII case only. Under Windows the system decides.
fn ascii_gleich(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A folder of the test, removed at the end.
struct Testordner(PathBuf);

impl Testordner {
    fn neu() -> Testordner {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("lauf-arbeitsordner-win-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("folder");
        Testordner(p)
    }
}

impl Drop for Testordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The state folder of the marks through `std`.
struct StdAblage(PathBuf);

impl Ablage for StdAblage {
    fn sperrdatei(&self) -> std::io::Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.join(SPERR_DATEI))
    }

    fn liste(&self) -> std::io::Result<Option<File>> {
        match File::open(self.0.join(MARKEN_DATEI)) {
            Ok(d) => Ok(Some(d)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn anlegen(&self, name: &str) -> std::io::Result<Option<File>> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.0.join(name))
            .map(Some)
    }

    fn umbenennen(&self, name: &str) -> std::io::Result<()> {
        std::fs::rename(self.0.join(name), self.0.join(MARKEN_DATEI))
    }

    fn weg(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
}

/// The open working folder of the stand-in: its final path as the system gives it, with `\\?\`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Griff(String);

/// The stand-in of steps 5 to 6b.
struct Welt {
    /// Step 5: the final path of the working folder with `\\?\`; `None`: the folder cannot be opened.
    endpfad: Option<String>,
    /// Step 5b: the state folder of the marks.
    zustand: PathBuf,
    /// Step 6a: the bytes of the enclosure file; `None`: it cannot be opened.
    einschluss: Option<Vec<u8>>,
    /// Step 6b (a): the comparison of the system; `None`: every call fails (the answer is "not equal").
    ordinal: Option<fn(&str, &str) -> bool>,
    /// Step 6b (b): the data folders.
    daten: Result<[String; 2], DatenordnerFehler>,
    /// Step 6b (c): the key cannot be made.
    schluessel_kaputt: bool,
    /// The calls of the comparison of the system.
    vergleiche: Cell<usize>,
    spur: RefCell<Vec<String>>,
}

fn json_liste(pfade: &[&str]) -> String {
    let teile: Vec<String> = pfade
        .iter()
        .map(|p| format!("\"{}\"", p.replace('\\', "\\\\")))
        .collect();
    format!("[{}]", teile.join(","))
}

fn einschlussdatei_text(wurzeln: &[&str], programme: &[&str]) -> Vec<u8> {
    format!(
        r#"{{"fassung":1,"projektwurzeln":{},"programmordner":{},"shell":"powershell"}}"#,
        json_liste(wurzeln),
        json_liste(programme)
    )
    .into_bytes()
}

impl Welt {
    /// A working folder below the root [`WURZEL`], a good enclosure file, the data folders of the person `beispiel`.
    fn gut(zustand: &Path) -> Welt {
        Welt {
            endpfad: Some(format!(r"\\?\{PROJEKT}")),
            zustand: zustand.to_path_buf(),
            einschluss: Some(einschlussdatei_text(&[WURZEL], &[PROGRAMM])),
            ordinal: Some(ascii_gleich),
            daten: Ok([LOKAL.to_owned(), PROGRAMMDATEN.to_owned()]),
            schluessel_kaputt: false,
            vergleiche: Cell::new(0),
            spur: RefCell::default(),
        }
    }

    /// For step 6b alone: no state folder is needed.
    fn nur_6b() -> Welt {
        Welt::gut(Path::new("/heim/beispiel/nie"))
    }

    fn mit_daten(mut self, lokal: &str, programm: &str) -> Welt {
        self.daten = Ok([lokal.to_owned(), programm.to_owned()]);
        self
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }
}

/// The open working folder of step 5 at the final path `endpfad` (without `\\?\`).
fn ordner(endpfad: &str) -> Ordner<Griff> {
    Ordner {
        griff: Griff(format!(r"\\?\{endpfad}")),
        endpfad: endpfad.to_owned(),
    }
}

impl OrdnerSystem for Welt {
    type Griff = Griff;
    type Ablage = StdAblage;

    fn arbeitsordner_oeffnen(
        &self,
        pfad: &Path,
    ) -> Result<Griff, crate::ordnerschritte::Verweigert> {
        self.spur
            .borrow_mut()
            .push(format!("oeffnen {}", pfad.display()));
        self.endpfad
            .clone()
            .map(Griff)
            .ok_or(crate::ordnerschritte::Verweigert::Fehlt)
    }

    fn nicht_umgelenkt(&self, _pfad: &Path, _griff: &Griff) -> bool {
        self.spur.borrow_mut().push("nicht_umgelenkt".to_owned());
        true
    }

    fn endpfad(&self, griff: &Griff) -> Option<String> {
        Some(griff.0.clone())
    }

    fn ablage(&self, _zustand: &Path) -> Option<StdAblage> {
        self.spur.borrow_mut().push("marke".to_owned());
        Some(StdAblage(self.zustand.clone()))
    }

    fn zufall(&self) -> Option<String> {
        Some("a".repeat(32))
    }
}

impl EinschlussOrdner for Welt {
    type Griff = String;

    fn oeffnen(&self, pfad: &str) -> Result<String, OrdnerFehler> {
        self.spur.borrow_mut().push(format!("ordner {pfad}"));
        Ok(pfad.to_owned())
    }

    fn nicht_umgelenkt(&self, _pfad: &str, _griff: &String) -> Result<(), OrdnerFehler> {
        Ok(())
    }
}

impl EinschlussSystem for Welt {
    type Einschluss = std::io::Cursor<Vec<u8>>;

    fn einschluss_oeffnen(&self) -> Result<Self::Einschluss, einschlussdatei::Grund> {
        self.spur.borrow_mut().push("einschluss".to_owned());
        self.einschluss
            .clone()
            .map(std::io::Cursor::new)
            .ok_or(einschlussdatei::Grund::Oeffnen)
    }

    fn wurzeln(&self) -> Result<Wurzeln, einschlussdatei::Grund> {
        Ok(Wurzeln {
            profilordner: r"C:\Users\beispiel".to_owned(),
            windows_ordner: r"C:\Windows".to_owned(),
            programme_ordner: r"C:\Program Files".to_owned(),
        })
    }

    fn schutz_endpfad(&self, pfad: &str) -> Option<String> {
        Some(format!(r"\\?\{pfad}"))
    }
}

impl ArbeitsordnerSystem for Welt {
    fn gleich_ordinal(&self, a: &str, b: &str) -> bool {
        self.vergleiche.set(self.vergleiche.get() + 1);
        self.ordinal.is_some_and(|g| g(a, b))
    }

    fn datenordner(&self) -> Result<[String; 2], DatenordnerFehler> {
        self.spur.borrow_mut().push("datenordner".to_owned());
        self.daten.clone()
    }

    /// As `winsys::ordner_schluessel_von`: the final path without `\\?\` in drive form, then the pure rule of the key.
    fn schluessel(&self, griff: &Griff) -> Option<String> {
        self.spur.borrow_mut().push("schluessel".to_owned());
        if self.schluessel_kaputt {
            return None;
        }
        crate::datenordner::endpfad(&griff.0).and_then(|p| winsys::ordner_schluessel(p).ok())
    }
}

// ---- step 6b alone ----------------------------------------------------------------------------------------------------

/// Step 6b alone, with the data folders of the stand-in handed over as the order hands over those it read before step 3
/// ([`Orte::daten`]); so the trace shows only the calls of 6b itself.
fn pruefen<W: AsRef<str>>(w: &Welt, o: &Ordner<Griff>, wurzeln: &[W]) -> Result<String, Grund> {
    super::pruefen(w, o, wurzeln, &w.daten)
}

/// The chain as the order runs it: the places read once before step 3 ([`Orte::nehmen`]; the stand-in names its data folders
/// there and nowhere else), then steps 5 to 6b with them. The trace starts after the reading of the places.
fn kette(w: &Welt, e: &Eingabe<'_>) -> Result<Bis6b<Griff, String>, Fehler> {
    w.spur.borrow_mut().clear();
    let orte = Orte::nehmen(w);
    assert_eq!(w.spur(), ["datenordner"], "the places are read once");
    w.spur.borrow_mut().clear();
    schritte_5_bis_6b(w, e, FRIST, &orte, || Ok(None))
}

#[test]
fn a_folder_below_a_root_passes_in_the_order_a_b_c_and_gives_its_key() {
    let w = Welt::nur_6b();
    let schluessel = pruefen(&w, &ordner(PROJEKT), &[WURZEL]).expect("below the root");
    assert_eq!(schluessel.len(), 64);
    assert_eq!(winsys::ordner_schluessel(PROJEKT), Ok(schluessel));
    assert!(
        w.vergleiche.get() > 0,
        "(a) uses the comparison of the system"
    );
    // the data folders come from before step 3: 6b names none itself
    assert_eq!(w.spur(), ["schluessel"]);
}

#[test]
fn a_folder_equal_to_a_root_ends_with_69_and_one_below_passes() {
    for wurzel in [
        WURZEL,
        r"C:\heim\beispiel\Projekte\",
        r"c:\HEIM\beispiel\projekte",
    ] {
        let w = Welt::nur_6b();
        assert_eq!(
            pruefen(&w, &ordner(WURZEL), &[wurzel]),
            Err(Grund::WurzelGleich),
            "{wurzel}"
        );
        // (a) ends the step: no data folder is named, no key made
        assert_eq!(w.spur(), Vec::<String>::new(), "{wurzel}");
        // counter probe: a folder below the same root passes
        assert!(pruefen(&Welt::nur_6b(), &ordner(PROJEKT), &[wurzel]).is_ok());
        assert!(
            pruefen(
                &Welt::nur_6b(),
                &ordner(r"C:\heim\beispiel\Projekte\a\b"),
                &[wurzel]
            )
            .is_ok()
        );
    }
    // equal to one root, below another: refused (fail closed)
    assert_eq!(
        pruefen(
            &Welt::nur_6b(),
            &ordner(PROJEKT),
            &[r"C:\heim\beispiel", PROJEKT]
        ),
        Err(Grund::WurzelGleich)
    );
}

#[test]
fn a_folder_below_no_root_ends_with_69() {
    for endpfad in [
        r"C:\heim\beispiel\Projekte2\projekt",
        r"C:\heim\beispiel",
        r"C:\heim\beispiel\Andere",
        r"D:\heim\beispiel\Projekte\projekt",
    ] {
        let w = Welt::nur_6b();
        assert_eq!(
            pruefen(&w, &ordner(endpfad), &[WURZEL]),
            Err(Grund::NichtUnterWurzel),
            "{endpfad}"
        );
        assert_eq!(w.spur(), Vec::<String>::new(), "{endpfad}");
    }
    let keine: [&str; 0] = [];
    assert_eq!(
        pruefen(&Welt::nur_6b(), &ordner(PROJEKT), &keine),
        Err(Grund::NichtUnterWurzel)
    );
}

/// F7: only the comparison of the system accepts. When it fails, or when it tells two spellings apart that `winpfad::pfad_gleich`
/// takes as equal (KELVIN SIGN for `k`), the folder is not below the root, even though the broader comparison would say so.
#[test]
fn only_the_comparison_of_the_system_accepts() {
    let mut w = Welt::nur_6b();
    w.ordinal = None;
    assert_eq!(
        pruefen(&w, &ordner(PROJEKT), &[WURZEL]),
        Err(Grund::NichtUnterWurzel)
    );
    assert!(w.vergleiche.get() > 0);
    let kelvin = "C:\\heim\\beispiel\\Projekte\u{212a}";
    assert!(winpfad::pfad_gleich(kelvin, r"C:\heim\beispiel\Projektek"));
    assert_eq!(
        pruefen(
            &Welt::nur_6b(),
            &ordner(r"C:\heim\beispiel\Projektek\p"),
            &[kelvin]
        ),
        Err(Grund::NichtUnterWurzel)
    );
    // the pure rule with the broader comparison would have accepted it
    assert_eq!(
        unter_wurzel(
            r"C:\heim\beispiel\Projektek\p",
            &[kelvin],
            winpfad::pfad_gleich
        ),
        Ok(())
    );
}

#[test]
fn equal_below_and_above_a_data_folder_end_with_69_and_each_counter_probe_passes() {
    let lokal_wurzel = r"C:\Users\beispiel\AppData\Local";
    for (endpfad, wurzel, soll) in [
        (LOKAL, lokal_wurzel, Some(Lage::Gleich)),
        (
            r"C:\Users\beispiel\AppData\Local\agent-workbench2",
            lokal_wurzel,
            None,
        ),
        (
            r"C:\Users\beispiel\AppData\Local\agent-workbench\sitzung",
            lokal_wurzel,
            Some(Lage::Darunter),
        ),
        (
            r"C:\Users\beispiel\AppData\Local\agent-workbench2\sitzung",
            lokal_wurzel,
            None,
        ),
        (
            r"C:\Users\beispiel\AppData\Local",
            r"C:\Users\beispiel\AppData",
            Some(Lage::Darueber),
        ),
        (
            r"C:\Users\beispiel\AppData\LocalLow",
            r"C:\Users\beispiel\AppData",
            None,
        ),
        (PROGRAMMDATEN, r"C:\ProgramData", Some(Lage::Gleich)),
        (r"C:\ProgramData\agent-workbench2", r"C:\ProgramData", None),
        (
            r"C:\ProgramData\agent-workbench\halter",
            r"C:\ProgramData",
            Some(Lage::Darunter),
        ),
    ] {
        let w = Welt::nur_6b();
        let ergebnis = pruefen(&w, &ordner(endpfad), &[wurzel]);
        if let Some(l) = soll {
            assert_eq!(
                ergebnis,
                Err(Grund::Datenordner(DatenordnerFehler::Geschuetzt(l))),
                "{endpfad}"
            );
            // (b) ends the step before (c)
            assert_eq!(w.spur(), Vec::<String>::new(), "{endpfad}");
        } else {
            assert!(ergebnis.is_ok(), "{endpfad}: {ergebnis:?}");
            assert_eq!(w.spur(), ["schluessel"], "{endpfad}");
        }
    }
}

/// F7: the refusal of a data folder takes `winpfad::pfad_gleich`, which refuses more than the comparison of the system: a working
/// folder with KELVIN SIGN for the `k` of `agent-workbench` is refused, though the comparison of the stand-in tells them apart.
#[test]
fn the_data_folders_refuse_with_the_broader_comparison() {
    let endpfad = "C:\\Users\\beispiel\\AppData\\Local\\agent-wor\u{212a}bench";
    assert!(!ascii_gleich(endpfad, LOKAL));
    assert_eq!(
        pruefen(
            &Welt::nur_6b(),
            &ordner(endpfad),
            &[r"C:\Users\beispiel\AppData\Local"]
        ),
        Err(Grund::Datenordner(DatenordnerFehler::Geschuetzt(
            Lage::Gleich
        )))
    );
}

#[test]
fn a_root_of_the_data_folders_that_fails_ends_with_69_before_the_key() {
    let mut w = Welt::nur_6b();
    w.daten = Err(DatenordnerFehler::Wurzel);
    assert_eq!(
        pruefen(&w, &ordner(PROJEKT), &[WURZEL]),
        Err(Grund::Datenordner(DatenordnerFehler::Wurzel))
    );
    // the fault of the reading before step 3 ends the step at (b), before the key
    assert_eq!(w.spur(), Vec::<String>::new());
    // (a) still comes first: a folder equal to the root ends there, with its own reason
    assert_eq!(
        pruefen(&w, &ordner(WURZEL), &[WURZEL]),
        Err(Grund::WurzelGleich)
    );
}

#[test]
fn a_key_that_cannot_be_made_ends_with_69() {
    let mut w = Welt::nur_6b();
    w.schluessel_kaputt = true;
    assert_eq!(
        pruefen(&w, &ordner(PROJEKT), &[WURZEL]),
        Err(Grund::Schluessel)
    );
    assert_eq!(w.spur(), ["schluessel"]);
}

/// Every reason is the one line of contract 1 with 69 outside; it names no path and no SID. Inside only a refusal of the lock
/// has the code `einschluss.pfad_geschuetzt`.
#[test]
fn every_reason_is_69_einschluss_fehlt_outside() {
    for g in [
        Grund::WurzelGleich,
        Grund::NichtUnterWurzel,
        Grund::Datenordner(DatenordnerFehler::Geschuetzt(Lage::Gleich)),
        Grund::Datenordner(DatenordnerFehler::Geschuetzt(Lage::Darunter)),
        Grund::Datenordner(DatenordnerFehler::Geschuetzt(Lage::Darueber)),
        Grund::Datenordner(DatenordnerFehler::Wurzel),
        Grund::Schluessel,
    ] {
        let f = g.fehler();
        assert_eq!(f, Fehler::EinschlussFehlt, "{g:?}");
        assert_eq!(f.exitcode(), 69);
        // the line of contract 1, then the step: the lock of the data folders or the rest of 6b
        let schritt = if matches!(g, Grund::Datenordner(_)) {
            "6b.datenordner"
        } else {
            "6b.arbeitsordner"
        };
        assert_eq!(
            f.zeile(),
            format!("lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt={schritt})\n")
        );
        let soll =
            matches!(g, Grund::Datenordner(DatenordnerFehler::Geschuetzt(_))).then_some(GRUND);
        assert_eq!(g.code(), soll, "{g:?}");
    }
    let w = Welt::nur_6b();
    assert_eq!(
        arbeitsordner_pruefen(&w, &ordner(WURZEL), &[WURZEL], &w.daten),
        Err(Fehler::EinschlussFehlt)
    );
    assert!(arbeitsordner_pruefen(&w, &ordner(PROJEKT), &[WURZEL], &w.daten).is_ok());
    assert_eq!(
        arbeitsordner_pruefen(
            &w,
            &ordner(PROJEKT),
            &[WURZEL],
            &Err(DatenordnerFehler::Wurzel)
        ),
        Err(Fehler::EinschlussFehlt)
    );
}

fn spec() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/windows-einschluss")
}

fn json(pfad: &Path) -> Value {
    let text = std::fs::read_to_string(pfad).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", pfad.display()))
}

/// The twelve cases `aufruf-ordner-{gleich,unter,ueber}-daten-{lokal,programmdaten}[-gegenprobe]` of the contract through all
/// of step 6b: the root of the case is the project root, its known folder gives its data folder, the other data folder keeps its
/// usual place. A case that expects `einschluss.pfad_geschuetzt` ends with 69 at (b), a counter probe passes with a key.
#[test]
fn the_twelve_cases_of_the_contract_through_step_6b() {
    let ordner_ = spec();
    let mut namen: Vec<String> = std::fs::read_dir(ordner_.join("faelle"))
        .expect("faelle")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("aufruf-ordner-")
                && (n.contains("-daten-lokal") || n.contains("-daten-programmdaten"))
        })
        .collect();
    namen.sort();
    assert_eq!(namen.len(), 12, "{namen:?}");
    let (mut abgelehnt, mut bestanden) = (0, 0);
    for name in &namen {
        let fall = json(&ordner_.join("faelle").join(name));
        let soll = json(&ordner_.join("erwartet").join(name));
        let lage_ = &fall["lage"];
        let arbeitsordner = lage_["start_aendern"]["arbeitsordner"]
            .as_str()
            .expect("arbeitsordner");
        let wurzel = lage_["wurzel"]
            .as_str()
            .and_then(|w| w.strip_prefix("Projektwurzel "))
            .expect("wurzel");
        let (id, bekannt) = lage_["knownfolder"]
            .as_str()
            .and_then(|k| k.split_once(" = "))
            .expect("knownfolder");
        let w = match id {
            "FOLDERID_LocalAppData" => {
                Welt::nur_6b().mit_daten(&datenordner_von(bekannt), PROGRAMMDATEN)
            }
            "FOLDERID_ProgramData" => Welt::nur_6b().mit_daten(LOKAL, &datenordner_von(bekannt)),
            andere => panic!("{name}: {andere}"),
        };
        let ergebnis = pruefen(&w, &ordner(arbeitsordner), &[wurzel]);
        if soll["grund"] == GRUND {
            abgelehnt += 1;
            let g = ergebnis.expect_err(name);
            assert!(
                matches!(g, Grund::Datenordner(DatenordnerFehler::Geschuetzt(_))),
                "{name}: {g:?}"
            );
            assert_eq!(soll["exit"], 69, "{name}");
            // the line of the case is the line of contract 1; the start writes the cause after it
            assert_eq!(
                soll["stderr"],
                g.fehler().kern().zeile().trim_end(),
                "{name}"
            );
            assert_eq!(
                format!(
                    "{} (schritt=6b.datenordner)",
                    soll["stderr"].as_str().unwrap_or_default()
                ),
                g.fehler().zeile().trim_end(),
                "{name}"
            );
            assert_eq!(g.code(), Some(GRUND), "{name}");
        } else {
            bestanden += 1;
            assert!(name.ends_with("-gegenprobe.json"), "{name}");
            assert_eq!(soll["agent"], "laeuft", "{name}");
            assert!(ergebnis.is_ok(), "{name}: {ergebnis:?}");
        }
    }
    assert_eq!((abgelehnt, bestanden), (6, 6));
}

/// The test vector `fallregel.txt` of the contract through step 6b: the working folder at each path below its parent folder as
/// the project root. A line with a key gives exactly that key, from the final path of the handle (with `\\?\`, as the system
/// gives it); a refused line has no key, and step 6b ends with 69. So `k` and U+212A give two keys, `ß` passes, and two
/// spellings of a name give the key of the spelling that the final path carries.
#[test]
fn the_test_vector_fallregel_through_the_folder_key() {
    let text = std::fs::read_to_string(spec().join("fallregel.txt")).expect("fallregel.txt");
    let (mut mit, mut ohne) = (0, 0);
    for (nr, zeile) in text.lines().enumerate() {
        let z: Value =
            serde_json::from_str(zeile).unwrap_or_else(|e| panic!("line {}: {e}", nr + 1));
        let pfad = z["pfad"].as_str().expect("pfad");
        let eltern = pfad.rsplit_once('\\').map_or(pfad, |(e, _)| e);
        let w =
            Welt::nur_6b().mit_daten(r"Q:\lokal\agent-workbench", r"Q:\programm\agent-workbench");
        let ergebnis = pruefen(&w, &ordner(pfad), &[eltern]);
        if let Some(schluessel) = z["schluessel"].as_str() {
            assert_eq!(
                ergebnis.as_deref(),
                Ok(schluessel),
                "line {}: {pfad:?}",
                nr + 1
            );
            mit += 1;
        } else {
            assert_eq!(z["erwartet"], "abgelehnt", "line {}", nr + 1);
            let g = ergebnis.expect_err(pfad);
            assert_eq!(g.fehler().exitcode(), 69, "line {}", nr + 1);
            assert_eq!(
                w.schluessel(&ordner(pfad).griff),
                None,
                "line {}: {pfad:?}",
                nr + 1
            );
            ohne += 1;
        }
    }
    assert_eq!((mit, ohne), (22, 16), "the lines of the vector");
}

// ---- the chain of steps 5 to 6b ----------------------------------------------------------------------------------------

fn klassen() -> Vec<String> {
    ["oeffentlich", "intern", "kundendaten"]
        .map(str::to_owned)
        .to_vec()
}

fn eingabe<'a>(zustand: &'a Path, start: &'a Path, klassen: &'a [String]) -> Eingabe<'a> {
    Eingabe {
        arbeitsordner: PROJEKT,
        marker: false,
        kunde: None,
        klasse: "intern",
        klassen,
        zustand,
        startordner: start,
    }
}

const FRIST: Duration = Duration::from_millis(200);

#[test]
fn the_chain_runs_5_then_6a_then_6b_and_keeps_the_open_handles() {
    let (zustand, start) = (Testordner::neu(), Testordner::neu());
    let k = klassen();
    let w = Welt::gut(&zustand.0);
    let bis = kette(&w, &eingabe(&zustand.0, &start.0, &k)).expect("good start");
    assert_eq!(bis.ordner.griff, Griff(format!(r"\\?\{PROJEKT}")));
    assert_eq!(bis.ordner.endpfad, PROJEKT);
    assert_eq!(bis.einschluss.datei.projektwurzeln, [WURZEL]);
    assert_eq!(bis.einschluss.ordner.projektwurzeln, [WURZEL]);
    assert_eq!(bis.einschluss.ordner.programmordner, [PROGRAMM]);
    assert_eq!(winsys::ordner_schluessel(PROJEKT), Ok(bis.schluessel));
    assert_eq!(
        w.spur(),
        [
            format!("oeffnen {PROJEKT}"),
            "nicht_umgelenkt".to_owned(),
            "marke".to_owned(),
            "einschluss".to_owned(),
            format!("ordner {WURZEL}"),
            format!("ordner {PROGRAMM}"),
            "schluessel".to_owned(),
        ]
    );
}

#[test]
fn a_fault_of_step_5_ends_the_chain_before_6a() {
    let (zustand, start) = (Testordner::neu(), Testordner::neu());
    let k = klassen();
    let mut w = Welt::gut(&zustand.0);
    w.endpfad = None;
    let f = kette(&w, &eingabe(&zustand.0, &start.0, &k)).expect_err("missing");
    assert_eq!(f, Fehler::OrdnerFehlt);
    assert_eq!(f.exitcode(), 65);
    assert_eq!(w.spur(), [format!("oeffnen {PROJEKT}")]);
}

#[test]
fn a_fault_of_step_6a_ends_the_chain_with_69_before_6b() {
    let (zustand, start) = (Testordner::neu(), Testordner::neu());
    let k = klassen();
    let mut w = Welt::gut(&zustand.0);
    w.einschluss = None;
    let f = kette(&w, &eingabe(&zustand.0, &start.0, &k)).expect_err("no file");
    assert_eq!(f, Fehler::EinschlussFehlt);
    assert_eq!(w.spur().last().map(String::as_str), Some("einschluss"));
    assert_eq!(w.vergleiche.get(), 0, "6b never ran");
}

/// 6b takes the project roots of 6a: a working folder equal to the root of the file, or below no root of it, ends with 69.
#[test]
fn step_6b_in_the_chain_takes_the_roots_of_the_enclosure_file() {
    for (wurzeln, soll_ok) in [
        (&[PROJEKT][..], false),
        (&[r"C:\heim\beispiel\Andere"][..], false),
        (&[r"C:\heim\beispiel\Andere", WURZEL][..], true),
    ] {
        let (zustand, start) = (Testordner::neu(), Testordner::neu());
        let k = klassen();
        let mut w = Welt::gut(&zustand.0);
        w.einschluss = Some(einschlussdatei_text(wurzeln, &[PROGRAMM]));
        let r = kette(&w, &eingabe(&zustand.0, &start.0, &k));
        if soll_ok {
            assert!(r.is_ok(), "{wurzeln:?}: {r:?}");
        } else {
            assert_eq!(r.err(), Some(Fehler::EinschlussFehlt), "{wurzeln:?}");
            assert!(!w.spur().contains(&"schluessel".to_owned()), "{wurzeln:?}");
        }
    }
    // a data folder below the root of the file: 69 at (b)
    let (zustand, start) = (Testordner::neu(), Testordner::neu());
    let k = klassen();
    let mut w = Welt::gut(&zustand.0).mit_daten(
        r"C:\heim\beispiel\Projekte\projekt\agent-workbench",
        PROGRAMMDATEN,
    );
    let f = kette(&w, &eingabe(&zustand.0, &start.0, &k)).expect_err("above");
    assert_eq!(f, Fehler::EinschlussFehlt);
    // (b) refuses with the data folders read before step 3: the last call is one of 6a, no key is made
    assert_eq!(w.spur().last(), Some(&format!("ordner {PROGRAMM}")));
    // counter probe in the same world: a sibling of the data folder
    w.daten = Ok([
        r"C:\heim\beispiel\Projekte\projekt2\agent-workbench".to_owned(),
        PROGRAMMDATEN.to_owned(),
    ]);
    let (zustand2, start2) = (Testordner::neu(), Testordner::neu());
    w.zustand = zustand2.0.clone();
    assert!(kette(&w, &eingabe(&zustand2.0, &start2.0, &k)).is_ok());
}
