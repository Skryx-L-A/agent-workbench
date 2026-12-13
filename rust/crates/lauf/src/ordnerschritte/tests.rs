//! Steps 5 to 5c under Windows against a stand-in of the system: the code of every refusal, the order (F8 right after step 5,
//! no mark for a redirected folder, no mark with `marker`), the text of the mark from the final path, and step 5c with real
//! files on every system.

use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::*;
use crate::marke_regel::{Marke, Schreibung, lesen_marken_mit, schreiben_marken};
use crate::marke_win::{MARKEN_DATEI, SPERR_DATEI};

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// A folder of the test, removed at the end.
struct Ordner(PathBuf);

impl Ordner {
    fn neu() -> Ordner {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let p =
            std::env::temp_dir().join(format!("lauf-ordnerschritte-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("folder");
        Ordner(p)
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn klassen() -> Vec<String> {
    ["oeffentlich", "intern", "kundendaten"]
        .map(str::to_owned)
        .to_vec()
}

/// What the stand-in saw, in order.
type Spur = Rc<RefCell<Vec<String>>>;

/// The state folder of the stand-in through `std`.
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

/// The stand-in: what opening the working folder gives, whether it is redirected, its final path, and the state folder.
struct Attrappe {
    /// The refusal of the open of step 5; `None` opens.
    verweigert: Option<Verweigert>,
    umgelenkt: bool,
    endpfad: Option<String>,
    zustand: Option<PathBuf>,
    spur: Spur,
}

impl Attrappe {
    /// A folder that opens, is not redirected, with the final path `endpfad`, and the state folder `zustand`.
    fn neu(endpfad: &str, zustand: &Path) -> Attrappe {
        Attrappe {
            verweigert: None,
            umgelenkt: false,
            endpfad: Some(endpfad.to_owned()),
            zustand: Some(zustand.to_path_buf()),
            spur: Spur::default(),
        }
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }
}

/// The handle of the stand-in: the path it was opened with.
#[derive(Debug, PartialEq, Eq)]
struct Griff(String);

impl OrdnerSystem for Attrappe {
    type Griff = Griff;
    type Ablage = StdAblage;

    fn arbeitsordner_oeffnen(&self, pfad: &Path) -> Result<Griff, Verweigert> {
        self.spur
            .borrow_mut()
            .push(format!("oeffnen {}", pfad.display()));
        self.verweigert
            .map_or_else(|| Ok(Griff(pfad.to_string_lossy().into_owned())), Err)
    }

    fn nicht_umgelenkt(&self, pfad: &Path, griff: &Griff) -> bool {
        self.spur
            .borrow_mut()
            .push(format!("umgelenkt {} {}", pfad.display(), griff.0));
        !self.umgelenkt
    }

    fn endpfad(&self, _griff: &Griff) -> Option<String> {
        self.spur.borrow_mut().push("endpfad".to_owned());
        self.endpfad.clone()
    }

    fn ablage(&self, zustand: &Path) -> Option<StdAblage> {
        self.spur
            .borrow_mut()
            .push(format!("ablage {}", zustand.display()));
        self.zustand.clone().map(StdAblage)
    }

    fn zufall(&self) -> Option<String> {
        Some("a".repeat(32))
    }
}

const ARBEIT: &str = r"C:\heim\beispiel\projekt";
const END: &str = r"\\?\C:\Heim\Beispiel\Projekt";

fn eingabe<'a>(zustand: &'a Path, startordner: &'a Path, klassen: &'a [String]) -> Eingabe<'a> {
    Eingabe {
        arbeitsordner: ARBEIT,
        marker: false,
        kunde: Some("k-beispiel"),
        klasse: "intern",
        klassen,
        zustand,
        startordner,
    }
}

fn liste(o: &Ordner) -> Vec<Marke> {
    let t = std::fs::read(o.0.join(MARKEN_DATEI)).expect("file");
    lesen_marken_mit(&t, &klassen(), Schreibung::Windows).expect("valid")
}

const FRIST: Duration = Duration::from_millis(300);

#[test]
fn a_start_through_every_step_marks_the_final_path_and_keeps_the_handle() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let sys = Attrappe::neu(END, &zustand.0);
    let ordner = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).expect("passes");
    assert_eq!(ordner.griff, Griff(ARBEIT.to_owned()));
    assert_eq!(ordner.endpfad, r"C:\Heim\Beispiel\Projekt");
    let marken = liste(&zustand);
    assert_eq!(marken.len(), 1);
    assert_eq!(marken[0].ordner, r"C:\Heim\Beispiel\Projekt");
    assert_eq!(marken[0].kennung, "a".repeat(32));
    assert_eq!(marken[0].kunde.as_deref(), Some("k-beispiel"));
    assert_eq!(marken[0].klasse_hoch, "intern");
    assert_eq!(
        sys.spur(),
        vec![
            format!("oeffnen {ARBEIT}"),
            format!("umgelenkt {ARBEIT} {ARBEIT}"),
            "endpfad".to_owned(),
            format!("ablage {}", zustand.0.display()),
        ]
    );
}

#[test]
fn a_missing_folder_ends_step_5_with_65_and_nothing_else_runs() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let mut sys = Attrappe::neu(END, &zustand.0);
    sys.verweigert = Some(Verweigert::Fehlt);
    let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
    assert_eq!(f, Err(Fehler::OrdnerFehlt));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((65, "lauf.ordner_fehlt"))
    );
    assert_eq!(sys.spur(), vec![format!("oeffnen {ARBEIT}")]);
    assert!(!zustand.0.join(MARKEN_DATEI).exists());
}

/// A redirection the open of step 5 sees already (a junction a standard account may not follow) ends with 69, never with 65;
/// nothing after the open runs, also not with marker, and there is no mark.
#[test]
fn a_redirection_seen_by_the_open_ends_step_5_with_69_and_nothing_else_runs() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let mut sys = Attrappe::neu(END, &zustand.0);
    sys.verweigert = Some(Verweigert::Umgelenkt);
    let mut e = eingabe(&zustand.0, &start.0, &k);
    for marker in [false, true] {
        e.marker = marker;
        let f = pruefen(&sys, &e, FRIST).map(|o| o.endpfad);
        assert_eq!(f, Err(Fehler::EinschlussFehlt), "{marker}");
        assert_eq!(
            f.map_err(|f| (f.exitcode(), f.code())),
            Err((69, "lauf.einschluss_fehlt"))
        );
    }
    assert_eq!(
        sys.spur(),
        vec![format!("oeffnen {ARBEIT}"), format!("oeffnen {ARBEIT}")]
    );
    assert!(!zustand.0.join(MARKEN_DATEI).exists());
    assert!(!zustand.0.join(SPERR_DATEI).exists());
}

/// F8: a junction, a link or an 8.3 name ends with 69 right after step 5, before 5a and before the mark.
#[test]
fn a_redirected_folder_ends_with_69_and_never_gets_a_mark() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let mut sys = Attrappe::neu(END, &zustand.0);
    sys.umgelenkt = true;
    let mut e = eingabe(&zustand.0, &start.0, &k);
    // also with marker: F8 comes before step 5a
    for marker in [false, true] {
        e.marker = marker;
        let f = pruefen(&sys, &e, FRIST).map(|o| o.endpfad);
        assert_eq!(f, Err(Fehler::EinschlussFehlt), "{marker}");
        assert_eq!(
            f.map_err(|f| (f.exitcode(), f.code())),
            Err((69, "lauf.einschluss_fehlt"))
        );
    }
    assert!(sys.spur().iter().all(|s| !s.starts_with("ablage")));
    assert!(!zustand.0.join(MARKEN_DATEI).exists());
    assert!(!zustand.0.join(SPERR_DATEI).exists());
}

/// F3: a start with `marker` ends with 73 under Windows, before the mark.
#[test]
fn a_start_with_marker_ends_step_5a_with_73_and_writes_no_mark() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let sys = Attrappe::neu(END, &zustand.0);
    let mut e = eingabe(&zustand.0, &start.0, &k);
    e.marker = true;
    let f = pruefen(&sys, &e, FRIST).map(|o| o.endpfad);
    assert_eq!(f, Err(Fehler::MarkerOrdner));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((73, "lauf.marker_ordner"))
    );
    assert!(
        sys.spur()
            .iter()
            .all(|s| s != "endpfad" && !s.starts_with("ablage"))
    );
    assert!(!zustand.0.join(MARKEN_DATEI).exists());
}

#[test]
fn a_final_path_without_the_local_form_or_a_refused_state_folder_is_a_broken_mark() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    for end in [
        None,
        Some(r"C:\Heim\Beispiel\Projekt"),
        Some(r"\\?\UNC\server\share\projekt"),
        Some(r"\\?\Volume{0}\projekt"),
        Some(r"\\?\C:\"),
    ] {
        let mut sys = Attrappe::neu(END, &zustand.0);
        sys.endpfad = end.map(str::to_owned);
        let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
        assert_eq!(f, Err(Fehler::OrdnerMarkeKaputt), "{end:?}");
        assert!(sys.spur().iter().all(|s| !s.starts_with("ablage")));
    }
    let mut sys = Attrappe::neu(END, &zustand.0);
    sys.zustand = None;
    let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
    assert_eq!(f, Err(Fehler::OrdnerMarkeKaputt));
    assert_eq!(f.map_err(|f| f.exitcode()), Err(78));
    assert!(!zustand.0.join(MARKEN_DATEI).exists());
}

/// The VM case "second mark over a marked folder in another spelling": the folder above is marked with a higher class, a
/// start below it in another spelling ends with 77.
#[test]
fn a_second_mark_below_a_higher_marked_folder_in_another_spelling_ends_with_77() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let oben = Marke {
        ordner: r"C:\heim\BEISPIEL".to_owned(),
        kennung: "b".repeat(32),
        kunde: Some("k-beispiel".to_owned()),
        klasse_hoch: "kundendaten".to_owned(),
    };
    let text = schreiben_marken(&[oben]);
    std::fs::write(zustand.0.join(MARKEN_DATEI), &text).expect("mark");
    let sys = Attrappe::neu(END, &zustand.0);
    let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
    assert_eq!(f, Err(Fehler::OrdnerHoeherMarkiert));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((77, "lauf.ordner_hoeher_markiert"))
    );
    assert_eq!(
        std::fs::read_to_string(zustand.0.join(MARKEN_DATEI)).expect("read"),
        text
    );
}

#[test]
fn a_held_lock_of_the_mark_ends_with_78_after_the_time_limit() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let halter = StdAblage(zustand.0.clone())
        .sperrdatei()
        .expect("lock file");
    halter.lock().expect("held");
    let sys = Attrappe::neu(END, &zustand.0);
    let beginn = std::time::Instant::now();
    let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
    assert!(beginn.elapsed() >= FRIST);
    assert_eq!(f, Err(Fehler::OrdnerMarkeKaputt));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((78, "lauf.ordner_marke_kaputt"))
    );
}

/// Step 5c after the mark: the mark stays (the careful side, as under Unix).
#[test]
fn a_pid_file_next_to_the_start_file_ends_step_5c_with_73_after_the_mark() {
    let k = klassen();
    for name in SESSIONSDATEIEN {
        let (zustand, start) = (Ordner::neu(), Ordner::neu());
        std::fs::write(start.0.join(name), b"1").expect("pid file");
        let sys = Attrappe::neu(END, &zustand.0);
        let f = pruefen(&sys, &eingabe(&zustand.0, &start.0, &k), FRIST).map(|o| o.endpfad);
        assert_eq!(f, Err(Fehler::StartordnerBelegt), "{name}");
        assert_eq!(f.map_err(|f| f.exitcode()), Err(73));
        assert_eq!(liste(&zustand).len(), 1, "{name}");
    }
}

#[test]
fn the_prefix_of_the_final_path_goes_and_only_a_local_windows_path_is_left() {
    assert_eq!(ohne_vorsatz(r"\\?\C:\heim\x"), Some(r"C:\heim\x"));
    for schlecht in [
        r"C:\heim\x",
        r"\\?\UNC\server\share\x",
        r"\\?\Volume{0}\x",
        r"\\?\C:\",
        r"\\.\C:\heim\x",
        "",
    ] {
        assert_eq!(ohne_vorsatz(schlecht), None, "{schlecht}");
    }
}

#[test]
fn step_5c_refuses_a_file_a_folder_or_a_link_of_either_name() {
    let o = Ordner::neu();
    assert_eq!(startordner_frei(&o.0), Ok(()));
    assert_eq!(SESSIONSDATEIEN, ["suche.pid", "modellweg.pid"]);
    for name in SESSIONSDATEIEN {
        let p = o.0.join(name);
        std::fs::write(&p, b"").expect("file");
        assert_eq!(startordner_frei(&o.0), Err(Fehler::StartordnerBelegt));
        std::fs::remove_file(&p).expect("gone");
        std::fs::create_dir(&p).expect("folder");
        assert_eq!(startordner_frei(&o.0), Err(Fehler::StartordnerBelegt));
        std::fs::remove_dir(&p).expect("gone");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(o.0.join("nirgends"), &p).expect("link");
            assert_eq!(startordner_frei(&o.0), Err(Fehler::StartordnerBelegt));
            std::fs::remove_file(&p).expect("gone");
        }
        assert_eq!(startordner_frei(&o.0), Ok(()));
    }
    // any fault but "missing" is no free folder: under Unix a file in place of the folder gives ENOTDIR
    #[cfg(unix)]
    {
        std::fs::write(o.0.join("datei"), b"").expect("file");
        assert_eq!(
            startordner_frei(&o.0.join("datei")),
            Err(Fehler::StartordnerBelegt)
        );
    }
}

/// Both redirections of step 5, the one the open sees and F8, name the step `5.ordner` on standard error and never the path of
/// the working folder (decision of the orchestrator, 11.12.2026).
#[test]
fn a_redirection_of_step_5_names_its_step_and_no_path() {
    let (zustand, start) = (Ordner::neu(), Ordner::neu());
    let k = klassen();
    let e = eingabe(&zustand.0, &start.0, &k);
    let mut beim_oeffnen = Attrappe::neu(END, &zustand.0);
    beim_oeffnen.verweigert = Some(Verweigert::Umgelenkt);
    let mut f8 = Attrappe::neu(END, &zustand.0);
    f8.umgelenkt = true;
    for sys in [&beim_oeffnen, &f8] {
        let zeile = pruefen(sys, &e, FRIST)
            .err()
            .map(|f| f.zeile())
            .unwrap_or_default();
        assert_eq!(
            zeile,
            "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=5.ordner)\n"
        );
        assert!(
            !zeile.contains(ARBEIT) && !zeile.contains('\\'),
            "{zeile:?}"
        );
    }
    // counter probe: a missing folder keeps its line of 65 without a cause
    let mut fehlt = Attrappe::neu(END, &zustand.0);
    fehlt.verweigert = Some(Verweigert::Fehlt);
    assert_eq!(
        pruefen(&fehlt, &e, FRIST).err().map(|f| f.zeile()),
        Some("lauf.ordner_fehlt: Arbeitsordner fehlt oder ist kein Ordner\n".to_owned())
    );
}
