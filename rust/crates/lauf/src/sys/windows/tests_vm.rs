//! The tests of steps 5 to 6b under Windows on the function level against [`Echt`], with real folders of their own below the
//! folder of temporary files (by its long final path, no 8.3 name on the way unless a case asks for one). Each case has its
//! counter probe and removes its folders at the end. A case that needs an elevated token or `%ProgramData%` checks the token
//! first and writes `GEMESSEN` or `NICHT GEMESSEN` to stderr; each branch asks for exactly one answer. A case that needs an 8.3
//! name and finds none on the volume says `NICHT GEMESSEN` the same way.
//!
//! The names begin with `vm_` and the number of the point of the test list of steps 5 to 6b, so one filter runs them all
//! (`cargo test -p lauf --lib vm_`). The run of the whole program is the test target `tests/ganzlauf_win.rs`.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use einschluss::konfig_windows::{DateisystemFehler, OrdnerFehler, Wurzeln};

use super::Echt;
use crate::arbeitsordner_win::ArbeitsordnerSystem;
use crate::datenordner::{DatenordnerFehler, Lage};
use crate::einschlussdatei::{EinschlussSystem, Grund};
use crate::fehler::Fehler;
use crate::marke_win::{Ablage as _, MARKEN_DATEI, SPERR_DATEI, SPERR_FRIST};
use crate::ordnerschritte::{Eingabe, Ordner, OrdnerSystem};

// ---- Helpers ----------------------------------------------------------------------------------------------------------------

static ZAEHLER: AtomicU32 = AtomicU32::new(0);

/// The folder of temporary files by its final path, without `\\?\` and without a `\` at the end (the long name, also when the
/// environment names it with an 8.3 name).
fn temp_lang() -> String {
    let tmp = std::env::temp_dir();
    let tmp = tmp
        .to_str()
        .expect("temp folder in UTF-8")
        .trim_end_matches('\\');
    let griff = winsys::ordner_oeffnen(Path::new(tmp)).expect("open the temp folder");
    let lang = winsys::kanonisch(&griff).expect("final path of the temp folder");
    lang.strip_prefix(r"\\?\")
        .expect("prefix of the final path")
        .to_owned()
}

/// A throw-away folder of one test: an own folder of the person (`winsys::eigen_anlegen`) below the folder of temporary files,
/// removed with everything in it when the value is dropped. `remove_dir_all` follows no junction.
struct Wegwerf(PathBuf);

impl Wegwerf {
    fn neu(name: &str) -> Wegwerf {
        let n = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let pfad =
            PathBuf::from(temp_lang()).join(format!("lauf-vm-{name}-{}-{n}", std::process::id()));
        drop(winsys::eigen_anlegen(&pfad, winsys::Art::Ordner).expect("own folder of the test"));
        Wegwerf(pfad)
    }

    fn pfad(&self) -> &Path {
        &self.0
    }

    /// A plain folder `name` (made with `std`, so its list comes from the own folder above).
    fn ordner(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        std::fs::create_dir_all(&p).expect("folder of the test");
        p
    }

    /// An own folder `name` of the person (`winsys::eigen_anlegen`), as the state folder of the marks must be.
    fn eigen(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        drop(winsys::eigen_anlegen(&p, winsys::Art::Ordner).expect("own folder"));
        p
    }
}

impl Drop for Wegwerf {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(p: &Path) -> &str {
    p.to_str().expect("path in UTF-8")
}

/// A junction `link` to `ziel` (`mklink /J`).
fn junction(link: &Path, ziel: &Path) {
    let st = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(ziel)
        .stdout(Stdio::null())
        .status()
        .expect("mklink");
    assert!(st.success(), "mklink /J");
}

/// The 8.3 form of the existing path `p` (`%~sI` of `cmd`), when it differs from the long form; `None` when the volume makes no
/// 8.3 names.
fn kurzname(p: &Path) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let aus = Command::new("cmd")
        .raw_arg(format!("/d /c for %I in (\"{}\") do @echo %~sI", text(p)))
        .output()
        .ok()?;
    let kurz = String::from_utf8(aus.stdout).ok()?;
    let kurz = kurz.trim();
    (!kurz.is_empty() && !kurz.eq_ignore_ascii_case(text(p))).then(|| PathBuf::from(kurz))
}

/// Whether the token of this process is elevated: the group list holds the high or the system integrity level
/// (`S-1-16-12288`, `S-1-16-16384`). `winsys` has no call for it; `whoami /groups` names the SIDs in every language.
fn erhoeht() -> bool {
    Command::new("whoami")
        .arg("/groups")
        .output()
        .ok()
        .and_then(|a| String::from_utf8(a.stdout).ok())
        .is_some_and(|t| t.contains("S-1-16-12288") || t.contains("S-1-16-16384"))
}

/// `icacls <pfad> <args>`; the call must succeed.
fn icacls(pfad: &Path, args: &[&str]) {
    let st = Command::new("icacls")
        .arg(pfad)
        .args(args)
        .stdout(Stdio::null())
        .status()
        .expect("icacls");
    assert!(st.success(), "icacls {args:?}");
}

/// The list of a file kept by the administrators that the person `sid` only reads: owner `BUILTIN\Administrators`, a protected
/// list with full access for the administrators and `SYSTEM` and read for `sid` (`O:BAD:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;FR;;;<sid>)`).
fn verwaltet_setzen(pfad: &Path, sid: &str) {
    icacls(pfad, &["/setowner", "*S-1-5-32-544"]);
    let leser = format!("*{sid}:R");
    icacls(
        pfad,
        &[
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-32-544:F",
            "*S-1-5-18:F",
            &leser,
        ],
    );
}

const KLASSEN: [&str; 3] = ["oeffentlich", "intern", "kundendaten"];

fn klassen() -> Vec<String> {
    KLASSEN.iter().map(|k| (*k).to_owned()).collect()
}

/// The input of steps 5 to 5d for the working folder `arbeitsordner` with the class `klasse`, the state folder `zustand` and the
/// folder of the start file `startordner`; no marker, no continuation, the customer of the examples.
fn eingabe<'a>(
    arbeitsordner: &'a str,
    klasse: &'a str,
    klassen: &'a [String],
    zustand: &'a Path,
    startordner: &'a Path,
) -> Eingabe<'a> {
    Eingabe {
        arbeitsordner,
        marker: false,
        kunde: Some("k-beispiel"),
        klasse,
        klassen,
        zustand,
        startordner,
    }
}

fn schritt_5(e: &Eingabe<'_>) -> Result<Ordner<std::fs::File>, Fehler> {
    crate::ordnerschritte::pruefen(&Echt, e, SPERR_FRIST)
}

/// The working folder `pfad` opened by step 5 and taken by its final path, for a check of step 6b alone.
fn offen<S: OrdnerSystem>(sys: &S, pfad: &Path) -> Ordner<S::Griff> {
    let griff = sys.arbeitsordner_oeffnen(pfad).expect("step 5 opens it");
    let endpfad = sys.endpfad(&griff).expect("final path");
    let endpfad = crate::ordnerschritte::ohne_vorsatz(&endpfad)
        .expect("a local Windows path")
        .to_owned();
    Ordner { griff, endpfad }
}

fn ist_schluessel(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The text of an enclosure file with the project roots `wurzeln` and the program folders `programme`.
fn einschluss_text(wurzeln: &[&str], programme: &[&str]) -> String {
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
        liste(programme)
    )
}

/// [`Echt`] with the enclosure file read from a file of the test (`einschluss`) instead of its place below `%ProgramData%`, and,
/// with `daten`, the two data folders of step 6b given instead of named by the system (the D: cases of point 20). Every other call
/// is the one of [`Echt`].
struct MitDatei {
    einschluss: Option<PathBuf>,
    daten: Option<[String; 2]>,
}

impl MitDatei {
    fn datei(einschluss: &Path) -> MitDatei {
        MitDatei {
            einschluss: Some(einschluss.to_path_buf()),
            daten: None,
        }
    }
}

impl OrdnerSystem for MitDatei {
    type Griff = std::fs::File;
    type Ablage = super::Ablage;

    fn arbeitsordner_oeffnen(
        &self,
        pfad: &Path,
    ) -> Result<std::fs::File, crate::ordnerschritte::Verweigert> {
        Echt.arbeitsordner_oeffnen(pfad)
    }

    fn nicht_umgelenkt(&self, pfad: &Path, griff: &std::fs::File) -> bool {
        OrdnerSystem::nicht_umgelenkt(&Echt, pfad, griff)
    }

    fn endpfad(&self, griff: &std::fs::File) -> Option<String> {
        Echt.endpfad(griff)
    }

    fn ablage(&self, zustand: &Path) -> Option<super::Ablage> {
        Echt.ablage(zustand)
    }

    fn zufall(&self) -> Option<String> {
        Echt.zufall()
    }
}

impl ArbeitsordnerSystem for MitDatei {
    fn gleich_ordinal(&self, a: &str, b: &str) -> bool {
        Echt.gleich_ordinal(a, b)
    }

    fn datenordner(&self) -> Result<[String; 2], DatenordnerFehler> {
        self.daten.clone().map_or_else(|| Echt.datenordner(), Ok)
    }

    fn schluessel(&self, griff: &std::fs::File) -> Option<String> {
        Echt.schluessel(griff)
    }
}

impl einschluss::konfig_windows::Ordner for MitDatei {
    type Griff = std::fs::File;

    fn oeffnen(&self, pfad: &str) -> Result<std::fs::File, OrdnerFehler> {
        einschluss::konfig_windows::Ordner::oeffnen(&Echt, pfad)
    }

    fn nicht_umgelenkt(&self, pfad: &str, griff: &std::fs::File) -> Result<(), OrdnerFehler> {
        einschluss::konfig_windows::Ordner::nicht_umgelenkt(&Echt, pfad, griff)
    }
}

impl EinschlussSystem for MitDatei {
    type Einschluss = std::fs::File;

    fn einschluss_oeffnen(&self) -> Result<std::fs::File, Grund> {
        let pfad = self.einschluss.as_ref().ok_or(Grund::Oeffnen)?;
        std::fs::File::open(pfad).map_err(|_| Grund::Oeffnen)
    }

    fn wurzeln(&self) -> Result<Wurzeln, Grund> {
        Echt.wurzeln()
    }

    fn schutz_endpfad(&self, pfad: &str) -> Option<String> {
        Echt.schutz_endpfad(pfad)
    }
}

/// Step 6a with the enclosure file `text`, written into the folder `w`, against the real folders of the system.
fn schritt_6a(w: &Wegwerf, text: &str) -> Result<(), Grund> {
    let datei = w.pfad().join("einschluss.json");
    std::fs::write(&datei, text).expect("enclosure file of the test");
    let sys = MitDatei::datei(&datei);
    // the protected folders as the order reads them before step 3
    let schutz = crate::einschlussdatei::schutzordner(&sys);
    crate::einschlussdatei::pruefen(&sys, &schutz).map(drop)
}

// ---- Steps 5 to 5d (points 8 to 13) -------------------------------------------------------------------------------------------

/// Point 8: a missing working folder ends step 5 with 65 `lauf.ordner_fehlt`. Counter probe: the existing folder passes.
#[test]
fn vm_08_a_missing_working_folder_ends_with_65() {
    let w = Wegwerf::neu("p08");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let fehlt = w.pfad().join("fehlt");
    let r = schritt_5(&eingabe(text(&fehlt), "intern", &k, &zustand, w.pfad()));
    assert_eq!(r.err(), Some(Fehler::OrdnerFehlt));
    assert_eq!(Fehler::OrdnerFehlt.exitcode(), 65);
    let da = w.ordner("arbeit");
    let ok = schritt_5(&eingabe(text(&da), "intern", &k, &zustand, w.pfad()))
        .expect("an existing folder passes");
    assert!(ok.endpfad.eq_ignore_ascii_case(text(&da)), "{}", ok.endpfad);
}

/// Point 9: a junction as the working folder ends right after step 5 (F8) with 69 `lauf.einschluss_fehlt`, and neither
/// `ordnermarken.json` nor `ordnermarken.lock` comes to be. Counter probe: its target passes and makes both.
///
/// Expected in both accounts: 69. As a standard account `winsys::ordner_oeffnen(link)` gives `Umgelenkt` already, and step 5
/// ends with 69 for that redirection. Elevated the open follows the junction, and F8 refuses it with 69. The test writes the
/// answer of `winsys::ordner_oeffnen(link)`, the code and the token to stderr with `GEMESSEN` before it checks, so every run
/// shows which of the two ways it took.
#[test]
#[allow(clippy::print_stderr)]
fn vm_09_a_junction_as_working_folder_ends_with_69_without_a_mark() {
    let w = Wegwerf::neu("p09");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let ziel = w.ordner("ziel");
    let link = w.pfad().join("link");
    junction(&link, &ziel);
    let r = schritt_5(&eingabe(text(&link), "intern", &k, &zustand, w.pfad()));
    eprintln!(
        "vm_09: GEMESSEN {:?}; winsys::ordner_oeffnen(link) = {:?}; erhoeht={}",
        r.as_ref().err(),
        winsys::ordner_oeffnen(&link).map(drop),
        erhoeht()
    );
    assert_eq!(r.err(), Some(Fehler::EinschlussFehlt));
    assert!(std::fs::symlink_metadata(zustand.join(MARKEN_DATEI)).is_err());
    assert!(std::fs::symlink_metadata(zustand.join(SPERR_DATEI)).is_err());
    schritt_5(&eingabe(text(&ziel), "intern", &k, &zustand, w.pfad())).expect("the target passes");
    assert!(zustand.join(MARKEN_DATEI).is_file());
    assert!(zustand.join(SPERR_DATEI).is_file());
}

/// Point 10: a mark `kundendaten` on `...\BEISPIEL`; a start in `...\beispiel\projekt`, the path in lower case, with `intern` ends
/// with 77 `lauf.ordner_hoeher_markiert`. Counter probe: the same start with `kundendaten` passes.
#[test]
fn vm_10_a_higher_mark_above_in_another_spelling_ends_with_77() {
    let w = Wegwerf::neu("p10");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let oben = w.ordner("BEISPIEL");
    let projekt = w.ordner(r"BEISPIEL\projekt");
    schritt_5(&eingabe(text(&oben), "kundendaten", &k, &zustand, w.pfad()))
        .expect("the mark kundendaten above");
    let klein = text(&projekt).to_lowercase();
    assert_ne!(klein, text(&projekt));
    let r = schritt_5(&eingabe(&klein, "intern", &k, &zustand, w.pfad()));
    assert_eq!(r.err(), Some(Fehler::OrdnerHoeherMarkiert));
    assert_eq!(Fehler::OrdnerHoeherMarkiert.exitcode(), 77);
    schritt_5(&eingabe(&klein, "kundendaten", &k, &zustand, w.pfad()))
        .expect("the same class passes");
}

/// The variable that makes [`vm_hilfe_sperre_halten`] the second process of point 11: the path of the lock file.
const SPERRE_VARIABLE: &str = "LAUF_VM_SPERRE";

/// The mark the second process of point 11 writes once it holds the lock.
const MARKE_GEHALTEN: &str = "gehalten";

/// How long point 11 waits for [`MARKE_GEHALTEN`] before it ends the second process and fails loudly.
const HILFE_FRIST: Duration = Duration::from_secs(30);

/// The second process of point 11, not a test of its own: with [`SPERRE_VARIABLE`] set it opens the lock file as an own file,
/// takes the exclusive lock (`LockFileEx` through `File::lock`), writes [`MARKE_GEHALTEN`] on a line of its own and holds the
/// lock until its standard input ends. With `--nocapture` libtest writes the head `test ... ... ` without a line end first, so
/// the mark starts with a line end of its own.
#[test]
#[ignore = "the second process of point 11; vm_11 starts it"]
fn vm_hilfe_sperre_halten() {
    let Some(pfad) = std::env::var_os(SPERRE_VARIABLE) else {
        return;
    };
    let datei = winsys::eigen_oeffnen(Path::new(&pfad), winsys::Art::Datei, true)
        .expect("the lock file as an own file");
    datei.lock().expect("the exclusive lock");
    let mut aus = std::io::stdout().lock();
    writeln!(aus, "\n{MARKE_GEHALTEN}").expect("stdout");
    aus.flush().expect("stdout");
    drop(aus);
    let mut rest = String::new();
    let _ = std::io::stdin().read_line(&mut rest);
    drop(datei);
}

/// Point 11: a second process holds the lock file with `LockFileEx`; the start ends after the time limit of the lock (5 s) with
/// 78 `lauf.ordner_marke_kaputt`. Counter probe: after the second process lets go the same start passes at once.
#[test]
#[allow(clippy::print_stderr)]
fn vm_11_a_lock_held_by_a_second_process_ends_after_5_s_with_78() {
    let w = Wegwerf::neu("p11");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let arbeit = w.ordner("arbeit");
    // the lock file as the program makes it
    drop(
        Echt.ablage(&zustand)
            .expect("state folder")
            .sperrdatei()
            .expect("lock file"),
    );
    let mut zweiter = Command::new(std::env::current_exe().expect("own test program"))
        .args([
            "--ignored",
            "--exact",
            "sys::windows::tests_vm::vm_hilfe_sperre_halten",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(SPERRE_VARIABLE, zustand.join(SPERR_DATEI))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("second process");
    let aus = zweiter.stdout.take().expect("stdout of the second process");
    // the reader lives until the end of the second process, so its last lines find an open pipe; it reports the mark once,
    // also behind the head of libtest on the same line
    let (melden, gemeldet) = std::sync::mpsc::channel();
    let leser = std::thread::spawn(move || {
        let mut offen = true;
        for z in std::io::BufReader::new(aus).lines().map_while(Result::ok) {
            if offen && z.trim_end().ends_with(MARKE_GEHALTEN) {
                offen = false;
                let _ = melden.send(());
            }
        }
    });
    if gemeldet.recv_timeout(HILFE_FRIST).is_err() {
        let _ = zweiter.kill();
        let _ = zweiter.wait();
        panic!("vm_11: the second process did not write `{MARKE_GEHALTEN}` within {HILFE_FRIST:?}");
    }
    let beginn = Instant::now();
    let r = schritt_5(&eingabe(text(&arbeit), "intern", &k, &zustand, w.pfad()));
    let dauer = beginn.elapsed();
    eprintln!(
        "vm_11: GEMESSEN Ende nach {} ms: {:?}",
        dauer.as_millis(),
        r.as_ref().err()
    );
    assert_eq!(r.err(), Some(Fehler::OrdnerMarkeKaputt));
    assert!(dauer >= SPERR_FRIST, "{dauer:?}");
    assert!(dauer < SPERR_FRIST + Duration::from_secs(10), "{dauer:?}");
    drop(zweiter.stdin.take());
    leser.join().expect("reader of the second process");
    assert!(zweiter.wait().expect("end of the second process").success());
    let beginn = Instant::now();
    schritt_5(&eingabe(text(&arbeit), "intern", &k, &zustand, w.pfad()))
        .expect("without the second process the start passes");
    assert!(beginn.elapsed() < SPERR_FRIST);
}

/// Point 12: a start with `marker` ends with 73 `lauf.marker_ordner`. Counter probe: without it the same start passes.
#[test]
fn vm_12_a_start_with_marker_ends_with_73() {
    let w = Wegwerf::neu("p12");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let arbeit = w.ordner("arbeit");
    let mut e = eingabe(text(&arbeit), "intern", &k, &zustand, w.pfad());
    e.marker = true;
    assert_eq!(schritt_5(&e).err(), Some(Fehler::MarkerOrdner));
    assert_eq!(Fehler::MarkerOrdner.exitcode(), 73);
    e.marker = false;
    schritt_5(&e).expect("without marker");
}

/// Point 13: a first start makes `ordnermarken.json`, the file passes `eigen_oeffnen(Art::Datei)` and names the final path; a
/// second start with the same class passes and leaves the list as it was.
#[test]
fn vm_13_the_first_start_makes_an_own_list_and_a_second_one_passes() {
    let w = Wegwerf::neu("p13");
    let zustand = w.eigen("zustand");
    let k = klassen();
    let arbeit = w.ordner("arbeit");
    let e = eingabe(text(&arbeit), "intern", &k, &zustand, w.pfad());
    let erster = schritt_5(&e).expect("first start");
    let liste = zustand.join(MARKEN_DATEI);
    drop(winsys::eigen_oeffnen(&liste, winsys::Art::Datei, true).expect("an own file"));
    let vorher = std::fs::read_to_string(&liste).expect("the list");
    assert!(
        vorher.contains(&erster.endpfad.replace('\\', "\\\\")),
        "{vorher}"
    );
    drop(erster);
    schritt_5(&e).expect("second start with the same class");
    assert_eq!(std::fs::read_to_string(&liste).expect("the list"), vorher);
}

// ---- Step 6a (points 14 to 18; point 19 is `tests_6a::every_error_of_winsys_has_its_stage`) ----------------------------------

/// Point 14: a program folder below a project root ends step 6a with 69 (`Dateisystem(Ueberlappt)`). Counter probe: beside it
/// the file passes.
#[test]
fn vm_14_a_program_folder_below_a_project_root_overlaps() {
    let w = Wegwerf::neu("p14");
    let wurzel = w.ordner("wurzel");
    let drin = w.ordner(r"wurzel\programm");
    let daneben = w.ordner("programm");
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&drin)])),
        Err(Grund::Dateisystem(DateisystemFehler::Ueberlappt))
    );
    assert_eq!(
        Grund::Dateisystem(DateisystemFehler::Ueberlappt).fehler(),
        Fehler::EinschlussFehlt
    );
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&daneben)])),
        Ok(())
    );
}

/// A program folder outside the profile for point 15: a name on the drive of the Windows folder that the test never makes.
/// Stages 10 and 11 are pure and come before stage 12, so `Geschuetzt` needs no folder there, and a standard account can run
/// the case without a right on the root of the drive.
fn programm_ausserhalb(name: &str) -> PathBuf {
    let windows = winsys::windows_ordner().expect("Windows folder");
    let laufwerk = windows
        .ancestors()
        .last()
        .expect("root of the drive")
        .to_path_buf();
    laufwerk.join(format!(
        "lauf-vm-{name}-{}-nie-angelegt",
        std::process::id()
    ))
}

/// Point 15, the profile and the folder above it (`C:\Users`), each as the system names it. With the program folder of the test
/// below `%TEMP%`, which lies in the profile, stage 10 comes first: `Ueberlappt`. With a program folder outside the profile it
/// is stage 11: `Geschuetzt`. Both end with 69. Counter probe: a root of the test passes.
#[test]
fn vm_15_a_the_profile_and_the_folder_above_it_end_with_69() {
    let w = Wegwerf::neu("p15a");
    let programm = w.ordner("programm");
    let draussen = programm_ausserhalb("p15a");
    let profil = winsys::profilordner().expect("profile");
    let benutzer = profil
        .parent()
        .expect("folder above the profile")
        .to_path_buf();
    for wurzel in [profil, benutzer] {
        assert_eq!(
            schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
            Err(Grund::Dateisystem(DateisystemFehler::Ueberlappt)),
            "{} mit dem Programmordner unter %TEMP%",
            wurzel.display()
        );
        assert_eq!(
            schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&draussen)])),
            Err(Grund::Dateisystem(DateisystemFehler::Geschuetzt)),
            "{} mit dem Programmordner {}",
            wurzel.display(),
            draussen.display()
        );
    }
    assert_eq!(
        Grund::Dateisystem(DateisystemFehler::Geschuetzt).fehler(),
        Fehler::EinschlussFehlt
    );
    let wurzel = w.ordner("wurzel");
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
        Ok(())
    );
}

/// Point 15, the Windows folder as the system names it: `Geschuetzt` (69), with the program folder of the test and with one
/// outside the profile.
#[test]
fn vm_15_b_the_windows_folder_ends_with_69() {
    let w = Wegwerf::neu("p15b");
    let wurzel = winsys::windows_ordner().expect("Windows folder");
    for programm in [w.ordner("programm"), programm_ausserhalb("p15b")] {
        assert_eq!(
            schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
            Err(Grund::Dateisystem(DateisystemFehler::Geschuetzt)),
            "{} mit dem Programmordner {}",
            wurzel.display(),
            programm.display()
        );
    }
}

/// Point 15, `Program Files` as the system names it: `Geschuetzt` (69), with the program folder of the test and with one outside
/// the profile.
#[test]
fn vm_15_c_program_files_ends_with_69() {
    let w = Wegwerf::neu("p15c");
    let wurzel = winsys::programme_ordner().expect("Program Files");
    for programm in [w.ordner("programm"), programm_ausserhalb("p15c")] {
        assert_eq!(
            schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
            Err(Grund::Dateisystem(DateisystemFehler::Geschuetzt)),
            "{} mit dem Programmordner {}",
            wurzel.display(),
            programm.display()
        );
    }
}

/// Point 16: a missing project root or program folder ends with 69 (`Fehlt`). Counter probe: with all folders there it passes.
#[test]
fn vm_16_a_missing_folder_of_the_file_ends_with_69() {
    let w = Wegwerf::neu("p16");
    let wurzel = w.ordner("wurzel");
    let programm = w.ordner("programm");
    let fehlt = w.pfad().join("fehlt");
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&fehlt)], &[text(&programm)])),
        Err(Grund::Dateisystem(DateisystemFehler::Fehlt))
    );
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&fehlt)])),
        Err(Grund::Dateisystem(DateisystemFehler::Fehlt))
    );
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
        Ok(())
    );
}

/// Point 17: a project root through a junction ends with 69 (`Umgelenkt`); so does a program folder by its 8.3 name, when the
/// volume makes one (otherwise `NICHT GEMESSEN` on stderr). Counter probe: the long paths pass.
///
/// Expected in both accounts: `Umgelenkt`. As a standard account the open of stage 12 gives `Umgelenkt` for the junction
/// already; elevated the open follows it and stage 13 refuses it. stderr names the answer of `winsys::ordner_oeffnen(link)`
/// and the token with `GEMESSEN`.
#[test]
#[allow(clippy::print_stderr)]
fn vm_17_a_redirected_folder_of_the_file_ends_with_69() {
    let w = Wegwerf::neu("p17");
    let wurzel = w.ordner("wurzel");
    let programm = w.ordner("programmordner-mit-langem-namen");
    let link = w.pfad().join("wurzel-link");
    junction(&link, &wurzel);
    let r = schritt_6a(&w, &einschluss_text(&[text(&link)], &[text(&programm)]));
    eprintln!(
        "vm_17: GEMESSEN Junction {r:?}; winsys::ordner_oeffnen(link) = {:?}; erhoeht={}",
        winsys::ordner_oeffnen(&link).map(drop),
        erhoeht()
    );
    assert_eq!(r, Err(Grund::Dateisystem(DateisystemFehler::Umgelenkt)));
    match kurzname(&programm) {
        Some(kurz) => {
            assert_eq!(
                schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&kurz)])),
                Err(Grund::Dateisystem(DateisystemFehler::Umgelenkt)),
                "{}",
                kurz.display()
            );
            eprintln!("vm_17: GEMESSEN 8.3-Name {} -> Umgelenkt", kurz.display());
        }
        None => eprintln!(
            "vm_17: NICHT GEMESSEN, der Datentraeger macht keine 8.3-Namen; der Fall 8.3 braucht einen mit 8dot3name"
        ),
    }
    assert_eq!(
        schritt_6a(&w, &einschluss_text(&[text(&wurzel)], &[text(&programm)])),
        Ok(())
    );
}

/// The folders on the way to the place of the enclosure file that this test made, to be removed deepest first.
struct Gemacht(Vec<PathBuf>);

impl Drop for Gemacht {
    fn drop(&mut self) {
        for p in self.0.iter().rev() {
            let _ = std::fs::remove_dir(p);
        }
    }
}

/// Point 18: the enclosure file at its real place `%ProgramData%\agent-workbench\lauf\<own SID>\einschluss.json`, read by
/// [`Echt`]: missing, owned by the person, or writable by the person ends step 6a with `Grund::Oeffnen` (69). Counter probe: owner
/// the administrators and the SID of the person as the one reader passes. Needs an elevated token (the folder of the person and
/// the owner); without one, or when the file is there already (the test never writes over it), stderr says `NICHT GEMESSEN`.
#[test]
#[allow(clippy::print_stderr)]
fn vm_18_the_enclosure_file_at_its_place_needs_its_owner_and_list() {
    let sid = winsys::eigene_sid().expect("own SID").text();
    let programmdaten = winsys::programmdaten().expect("ProgramData");
    let ort = crate::einschlussdatei::ort(text(&programmdaten), &sid).expect("place");
    let datei = PathBuf::from(&ort);
    if !erhoeht() {
        // without elevation the file is missing or not ours to make: one answer, Oeffnen
        if std::fs::symlink_metadata(&datei).is_err() {
            assert_eq!(Echt.einschluss_oeffnen().err(), Some(Grund::Oeffnen));
        }
        eprintln!(
            "vm_18: NICHT GEMESSEN, das Token ist nicht erhoeht; die Einschlussdatei unter %ProgramData% braucht einen Lauf als \
             erhoehter Administrator"
        );
        return;
    }
    if std::fs::symlink_metadata(&datei).is_ok() {
        eprintln!(
            "vm_18: NICHT GEMESSEN, {} besteht schon; der Test schreibt nicht darueber",
            datei.display()
        );
        return;
    }
    let mut gemacht = Gemacht(Vec::new());
    for p in datei
        .ancestors()
        .skip(1)
        .take_while(|p| *p != programmdaten.as_path())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if std::fs::symlink_metadata(p).is_err() {
            std::fs::create_dir(p).expect("folder on the way");
            gemacht.0.push(p.to_path_buf());
        }
    }
    let w = Wegwerf::neu("p18");
    let wurzel = w.ordner("wurzel");
    let programm = w.ordner("programm");
    let inhalt = einschluss_text(&[text(&wurzel)], &[text(&programm)]);
    // missing
    assert_eq!(Echt.einschluss_oeffnen().err(), Some(Grund::Oeffnen));
    let neu = |nach: &dyn Fn(&Path)| {
        let _ = std::fs::remove_file(&datei);
        std::fs::write(&datei, &inhalt).expect("enclosure file");
        verwaltet_setzen(&datei, &sid);
        nach(&datei);
    };
    // counter probe first: the list of the contract passes, through all stages
    neu(&|_| {});
    let ok = crate::einschlussdatei::pruefen(&Echt, &crate::einschlussdatei::schutzordner(&Echt))
        .map(drop);
    assert_eq!(ok, Ok(()));
    // the person may write
    let schreiben = format!("*{sid}:M");
    neu(&|d| icacls(d, &["/grant", &schreiben]));
    assert_eq!(Echt.einschluss_oeffnen().err(), Some(Grund::Oeffnen));
    // the person is the owner
    let besitzer = format!("*{sid}");
    neu(&|d| icacls(d, &["/setowner", &besitzer]));
    assert_eq!(Echt.einschluss_oeffnen().err(), Some(Grund::Oeffnen));
    let _ = std::fs::remove_file(&datei);
    eprintln!(
        "vm_18: GEMESSEN fehlt, Schreibrecht und Besitzer Person -> Oeffnen; Besitzer Administratoren mit Leser -> Ok"
    );
    drop(gemacht);
}

// ---- Step 6b (points 20 to 23) ------------------------------------------------------------------------------------------------

/// A folder that this test made outside its own throw-away folder, removed with its content at the end (only what it made).
struct Fremdort(Option<PathBuf>);

impl Fremdort {
    /// Makes `p` when it is missing; `Err` with the error of the system when it cannot be made.
    fn sichern(p: &Path) -> std::io::Result<Fremdort> {
        if p.is_dir() {
            return Ok(Fremdort(None));
        }
        std::fs::create_dir(p)?;
        Ok(Fremdort(Some(p.to_path_buf())))
    }
}

impl Drop for Fremdort {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}

/// Step 6b alone for the existing working folder `pfad` with the project root `wurzel`.
fn schritt_6b<S: ArbeitsordnerSystem>(
    sys: &S,
    pfad: &Path,
    wurzel: &Path,
) -> Result<String, crate::arbeitsordner_win::Grund> {
    let ordner = offen(sys, pfad);
    // the data folders as the order reads them before step 3
    crate::arbeitsordner_win::pruefen(sys, &ordner, &[text(wurzel)], &sys.datenordner())
}

/// One case of point 20 against the data folders of the system: the working folder `pfad` (made when missing, if it can be),
/// checked with its parent folder as the project root; `soll` is the expected place to a data folder, `None` a counter probe
/// that gets a key. A folder that cannot be made gives `NICHT GEMESSEN`.
#[allow(clippy::print_stderr)]
fn datenfall(name: &str, pfad: &Path, soll: Option<Lage>) -> bool {
    let mut orte = Vec::new();
    for p in pfad.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match Fremdort::sichern(p) {
            Ok(o) => orte.push(o),
            Err(e) => {
                eprintln!(
                    "vm_20 {name}: NICHT GEMESSEN, {} ist nicht anzulegen ({:?})",
                    p.display(),
                    e.raw_os_error()
                );
                return false;
            }
        }
    }
    let wurzel = pfad.parent().expect("parent folder");
    let r = schritt_6b(&Echt, pfad, wurzel);
    match soll {
        Some(lage) => assert_eq!(
            r,
            Err(crate::arbeitsordner_win::Grund::Datenordner(
                DatenordnerFehler::Geschuetzt(lage)
            )),
            "{name}"
        ),
        None => assert!(r.as_deref().is_ok_and(ist_schluessel), "{name}: {r:?}"),
    }
    eprintln!("vm_20 {name}: GEMESSEN {r:?}");
    drop(orte);
    true
}

/// Point 20: the twelve cases of the data folders with real folders. Equal to, below and above `%LOCALAPPDATA%\agent-workbench`
/// and `%ProgramData%\agent-workbench` end with 69; `agent-workbench2`, `AppData\LocalLow` and `ProgramData2` get a key. The two D:
/// cases take a given place of `ProgramData` below the folder of the test ([`MitDatei::daten`]), since the VM has no D:. A folder
/// below a data folder is made by the test and removed again; one that cannot be made is `NICHT GEMESSEN`.
#[test]
#[allow(clippy::print_stderr)]
fn vm_20_the_twelve_cases_of_the_data_folders() {
    let lokal = winsys::lokale_appdaten().expect("LocalAppData");
    let programm = winsys::programmdaten().expect("ProgramData");
    let sitzung = format!("lauf-vm-sitzung-{}", std::process::id());
    let appdata = lokal.parent().expect("AppData").to_path_buf();
    let mut gemessen = 0;
    for (name, pfad, soll) in [
        (
            "gleich-lokal",
            lokal.join("agent-workbench"),
            Some(Lage::Gleich),
        ),
        (
            "unter-lokal",
            lokal.join("agent-workbench").join(&sitzung),
            Some(Lage::Darunter),
        ),
        ("ueber-lokal", lokal.clone(), Some(Lage::Darueber)),
        (
            "gleich-lokal-gegenprobe",
            lokal.join("agent-workbench2"),
            None,
        ),
        (
            "unter-lokal-gegenprobe",
            lokal.join("agent-workbench2").join(&sitzung),
            None,
        ),
        ("ueber-lokal-gegenprobe", appdata.join("LocalLow"), None),
        (
            "gleich-programmdaten",
            programm.join("agent-workbench"),
            Some(Lage::Gleich),
        ),
        (
            "unter-programmdaten",
            programm.join("agent-workbench").join(&sitzung),
            Some(Lage::Darunter),
        ),
        (
            "gleich-programmdaten-gegenprobe",
            programm.join("agent-workbench2"),
            None,
        ),
        (
            "unter-programmdaten-gegenprobe",
            programm.join("agent-workbench2").join(&sitzung),
            None,
        ),
    ] {
        if datenfall(name, &pfad, soll) {
            gemessen += 1;
        }
    }
    // the D: cases: ProgramData moved, here below the folder of the test
    let w = Wegwerf::neu("p20");
    let verlegt = w.ordner(r"Daten\ProgramData");
    let daneben = w.ordner(r"Daten\ProgramData2");
    let sys = MitDatei {
        einschluss: None,
        daten: Some([
            Echt.datenordner().expect("data folders")[0].clone(),
            crate::datenordner::datenordner_von(text(&verlegt)),
        ]),
    };
    let oben = w.pfad().join("Daten");
    assert_eq!(
        schritt_6b(&sys, &verlegt, &oben),
        Err(crate::arbeitsordner_win::Grund::Datenordner(
            DatenordnerFehler::Geschuetzt(Lage::Darueber)
        ))
    );
    let r = schritt_6b(&sys, &daneben, &oben);
    assert!(r.as_deref().is_ok_and(ist_schluessel), "{r:?}");
    eprintln!("vm_20: GEMESSEN {gemessen} von 10 Faellen mit echten Ordnern, dazu 2 D:-Faelle");
}

/// Point 21: (a) `Projekt` opened as `projekt` gives the same key as by its own spelling; (b) the folders `k` and U+212A (Kelvin)
/// are two folders with two keys; (c) a working folder with `ß` passes steps 5 and 6b and gets a key.
#[test]
fn vm_21_the_folder_key() {
    let w = Wegwerf::neu("p21");
    let wurzel = w.ordner("wurzel");
    let projekt = w.ordner(r"wurzel\Projekt");
    let klein = wurzel.join("projekt");
    let von_gross = Echt.schluessel(&offen(&Echt, &projekt).griff).expect("key");
    let von_klein = Echt.schluessel(&offen(&Echt, &klein).griff).expect("key");
    assert!(ist_schluessel(&von_gross));
    assert_eq!(von_gross, von_klein);
    let ordner_k = w.ordner(r"wurzel\k");
    let kelvin = wurzel.join("\u{212a}");
    std::fs::create_dir(&kelvin).expect("the folder U+212A beside k");
    let von_k = Echt
        .schluessel(&offen(&Echt, &ordner_k).griff)
        .expect("key");
    let von_kelvin = Echt.schluessel(&offen(&Echt, &kelvin).griff).expect("key");
    assert_ne!(von_k, von_kelvin);
    let zustand = w.eigen("zustand");
    let kl = klassen();
    let strasse = w.ordner("wurzel\\stra\u{df}e");
    let ordner = schritt_5(&eingabe(text(&strasse), "intern", &kl, &zustand, w.pfad()))
        .expect("step 5 with ß");
    let von_strasse =
        crate::arbeitsordner_win::pruefen(&Echt, &ordner, &[text(&wurzel)], &Echt.datenordner())
            .expect("step 6b");
    assert!(ist_schluessel(&von_strasse));
}

/// Point 22: a junction and an 8.3 name as the working folder end the chain of steps 5 to 6b in step 5 (F8) with 69, before the
/// mark (no list, no lock file). The 8.3 case needs a volume with 8.3 names (otherwise `NICHT GEMESSEN`). Counter probe: the
/// long path runs through 6b and gets a key.
///
/// Expected in both accounts: 69 for the junction. As a standard account the open of step 5 gives `Umgelenkt` already;
/// elevated the open follows it and F8 refuses it. stderr names the answer of `winsys::ordner_oeffnen(link)` and the token
/// with `GEMESSEN`.
#[test]
#[allow(clippy::print_stderr)]
fn vm_22_junction_and_short_name_end_the_chain_in_step_5() {
    let w = Wegwerf::neu("p22");
    let wurzel = w.ordner("wurzel");
    let arbeit = w.ordner(r"wurzel\arbeitsordner-mit-langem-namen");
    let programm = w.ordner("programm");
    let datei = w.pfad().join("einschluss.json");
    std::fs::write(
        &datei,
        einschluss_text(&[text(&wurzel)], &[text(&programm)]),
    )
    .expect("file");
    let sys = MitDatei::datei(&datei);
    let k = klassen();
    let zustand = w.eigen("zustand");
    let kette = |pfad: &str| {
        crate::ablauf_win::schritte_5_bis_6b(
            &sys,
            &eingabe(pfad, "intern", &k, &zustand, w.pfad()),
            SPERR_FRIST,
            &crate::ablauf_win::Orte::nehmen(&sys),
            || Ok(None),
        )
        .map(|b| b.schluessel)
    };
    let link = wurzel.join("link");
    junction(&link, &arbeit);
    let r = kette(text(&link));
    eprintln!(
        "vm_22: GEMESSEN Junction {:?}; winsys::ordner_oeffnen(link) = {:?}; erhoeht={}",
        r.as_ref().err(),
        winsys::ordner_oeffnen(&link).map(drop),
        erhoeht()
    );
    assert_eq!(r, Err(Fehler::EinschlussFehlt));
    match kurzname(&arbeit) {
        Some(kurz) => {
            assert_eq!(
                kette(text(&kurz)),
                Err(Fehler::EinschlussFehlt),
                "{}",
                kurz.display()
            );
            eprintln!(
                "vm_22: GEMESSEN 8.3-Name {} -> 69 in Schritt 5",
                kurz.display()
            );
        }
        None => eprintln!(
            "vm_22: NICHT GEMESSEN, der Datentraeger macht keine 8.3-Namen; der Fall 8.3 braucht einen mit 8dot3name"
        ),
    }
    assert!(std::fs::symlink_metadata(zustand.join(MARKEN_DATEI)).is_err());
    assert!(std::fs::symlink_metadata(zustand.join(SPERR_DATEI)).is_err());
    let s = kette(text(&arbeit)).expect("the long path runs through 6b");
    assert!(ist_schluessel(&s));
}

/// Point 23: a project root in another spelling than the final path (upper case) passes step 6b; the key is that of the folder.
#[test]
fn vm_23_a_project_root_in_another_spelling_passes_6b() {
    let w = Wegwerf::neu("p23");
    let wurzel = w.ordner("Wurzel");
    let arbeit = w.ordner(r"Wurzel\arbeit");
    let gross = PathBuf::from(text(&wurzel).to_uppercase());
    assert_ne!(gross, wurzel);
    let s = schritt_6b(&Echt, &arbeit, &gross).expect("6b with the root in upper case");
    assert_eq!(Some(s), Echt.schluessel(&offen(&Echt, &arbeit).griff));
}

// ---- Condition 1 of the release: the held state folder of the marks --------------------------------------------------------

/// The held state folder of `marke_win` (`Echt::ablage`) blocks renaming and deleting the folder itself (the handle shares no
/// deletion), while renaming and removing a file inside still work (`umbenennen` and `weg` go by paths in the folder). The error
/// codes of the system go to stderr. Counter probe: after letting go both work.
#[test]
#[allow(clippy::print_stderr)]
fn vm_auflage_1_the_held_state_folder_cannot_be_renamed_or_deleted() {
    let w = Wegwerf::neu("auflage1");
    let zustand = w.eigen("zustand");
    let anders = w.pfad().join("zustand-anders");
    let ablage = Echt.ablage(&zustand).expect("state folder held");
    let umbenannt = std::fs::rename(&zustand, &anders);
    let geloescht = std::fs::remove_dir(&zustand);
    eprintln!(
        "vm_auflage_1: GEMESSEN gehalten: umbenennen {:?}, loeschen {:?}",
        umbenannt
            .as_ref()
            .err()
            .and_then(std::io::Error::raw_os_error),
        geloescht
            .as_ref()
            .err()
            .and_then(std::io::Error::raw_os_error)
    );
    assert!(umbenannt.is_err(), "rename while held");
    assert!(geloescht.is_err(), "delete while held");
    assert!(zustand.is_dir());
    // inside, by paths: a new file, renamed over the list, then removed
    drop(ablage.anlegen("neu").expect("make").expect("new file"));
    ablage.umbenennen("neu").expect("rename inside while held");
    assert!(zustand.join(MARKEN_DATEI).is_file());
    ablage.weg(MARKEN_DATEI);
    assert!(std::fs::symlink_metadata(zustand.join(MARKEN_DATEI)).is_err());
    drop(ablage);
    std::fs::rename(&zustand, &anders).expect("rename after letting go");
    std::fs::remove_dir(&anders).expect("delete after letting go");
    assert!(std::fs::symlink_metadata(&anders).is_err());
}

// ---- Step 8: the program of the search tool and the home of opencode ---------------------------------------------------------

/// Step 8, `programm_da`: a regular file is there; a missing path, a folder and a junction are not. Counter probe in the same
/// folder: the file itself. A symbolic link to the file counts as missing too, when the account may make one; else the test
/// says `NICHT GEMESSEN` for that part.
#[test]
#[allow(clippy::print_stderr)]
fn vm_such_mcp_a_regular_file_is_the_program_and_nothing_else() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let w = Wegwerf::neu("such");
    let datei = w.pfad().join("such-mcp.exe");
    std::fs::write(&datei, b"MZ").expect("file of the test");
    assert!(Echt.programm_da(&datei));
    assert!(!Echt.programm_da(&w.pfad().join("fehlt.exe")));
    let ordner = w.ordner("ordner.exe");
    assert!(!Echt.programm_da(&ordner));
    let j = w.pfad().join("verbindung.exe");
    junction(&j, &ordner);
    assert!(!Echt.programm_da(&j));
    let s = w.pfad().join("verweis.exe");
    match std::os::windows::fs::symlink_file(&datei, &s) {
        Ok(()) => {
            eprintln!("GEMESSEN: symbolic link to the file");
            assert!(!Echt.programm_da(&s));
        }
        Err(e) => eprintln!("NICHT GEMESSEN: symbolic link ({e})"),
    }
}

// ---- Step 8: the files of pi ----------------------------------------------------------------------------------------------

/// An app container SID of the form only, the reader of the cases; no profile is made.
const LESER: &str = "S-1-15-2-1-2-3-4-5-6-7";

/// Step 8, `summe`: the sha256 of a regular file; nothing for a missing path, a folder and a junction. Counter probe: another
/// content gives another sum.
#[test]
fn vm_pi_summe_reads_a_regular_file_and_no_reparse_point() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let w = Wegwerf::neu("summe");
    let datei = w.pfad().join("wb-gate.js");
    std::fs::write(&datei, b"huelle").expect("file of the test");
    assert_eq!(
        Echt.summe(&datei),
        Some(formate::kette::sha256_hex(b"huelle"))
    );
    std::fs::write(&datei, b"andere").expect("file of the test");
    assert_eq!(
        Echt.summe(&datei),
        Some(formate::kette::sha256_hex(b"andere"))
    );
    assert_eq!(Echt.summe(&w.pfad().join("fehlt.js")), None);
    let ordner = w.ordner("ordner.js");
    assert_eq!(Echt.summe(&ordner), None);
    let j = w.pfad().join("verbindung.js");
    junction(&j, &ordner);
    assert_eq!(Echt.summe(&j), None);
}

/// Step 8, `sitzungsordner_anlegen`: new once, then `Besteht`; a junction at the path is `Besteht` and keeps its target; a
/// session folder below a junction is `Umgelenkt` and is removed again. Counter probe: the folder made is the own folder of
/// `winsys::eigen_anlegen`.
#[test]
fn vm_pi_the_session_folder_is_new_own_and_not_redirected() {
    use crate::ablauf_win::sitzung::{Anlage, SitzungSystem};
    let w = Wegwerf::neu("sitzung");
    let wurzel = w.ordner("sitzungen");
    let s = wurzel.join("s-1");
    assert_eq!(Echt.sitzungsordner_anlegen(&s), Anlage::Neu);
    drop(winsys::eigen_oeffnen(&s, winsys::Art::Ordner, false).expect("own folder"));
    assert_eq!(Echt.sitzungsordner_anlegen(&s), Anlage::Besteht);
    let ziel = w.ordner("ziel");
    let j = wurzel.join("s-2");
    junction(&j, &ziel);
    assert_eq!(Echt.sitzungsordner_anlegen(&j), Anlage::Besteht);
    assert!(ziel.is_dir());
    let umweg = w.pfad().join("umweg");
    junction(&umweg, &wurzel);
    let unten = umweg.join("s-3");
    assert_eq!(Echt.sitzungsordner_anlegen(&unten), Anlage::Umgelenkt);
    assert!(std::fs::symlink_metadata(wurzel.join("s-3")).is_err());
}

/// Step 8, `leser_anlegen`: the folder and a file with the app container as reader carry exactly the list of
/// `winsys::eigen_anlegen_mit_leser` and the bytes; a second making fails and keeps the first. Counter probe: the same entries
/// opened with another reader are refused.
#[test]
fn vm_pi_the_files_carry_the_container_as_their_only_reader() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let w = Wegwerf::neu("leser");
    let leser = winsys::Sid::aus_text(LESER).expect("SID of the test");
    let anderer = winsys::Sid::aus_text("S-1-15-2-7-6-5-4-3-2-1").expect("SID of the test");
    let konfig = w.pfad().join("konfig");
    assert!(Echt.leser_anlegen(&konfig, LESER, None));
    let datei = konfig.join("models.json");
    assert!(Echt.leser_anlegen(&datei, LESER, Some(b"{}\n")));
    assert!(!Echt.leser_anlegen(&datei, LESER, Some(b"fremd")));
    assert_eq!(std::fs::read(&datei).expect("read"), b"{}\n");
    drop(
        winsys::eigen_oeffnen_mit_leser(&konfig, winsys::Art::Ordner, false, &leser)
            .expect("the list of the folder"),
    );
    drop(
        winsys::eigen_oeffnen_mit_leser(&datei, winsys::Art::Datei, true, &leser)
            .expect("the list of the file"),
    );
    for (p, art) in [(&konfig, winsys::Art::Ordner), (&datei, winsys::Art::Datei)] {
        assert!(
            winsys::eigen_oeffnen_mit_leser(p, art, false, &anderer).is_err(),
            "{}",
            p.display()
        );
    }
    assert!(!Echt.leser_anlegen(&w.pfad().join("x"), "S-1-5-21-1-2-3-1001", None));
}

/// `entfernen`: a file and an empty folder go; a folder with contents stays; a junction goes and its target keeps its file.
#[test]
fn vm_pi_removing_takes_one_entry_and_never_follows_a_junction() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let w = Wegwerf::neu("entfernen");
    let datei = w.pfad().join("mcp.json");
    std::fs::write(&datei, b"{}").expect("file of the test");
    Echt.entfernen(&datei);
    assert!(std::fs::symlink_metadata(&datei).is_err());
    let leer = w.ordner("leer");
    Echt.entfernen(&leer);
    assert!(std::fs::symlink_metadata(&leer).is_err());
    let voll = w.ordner("voll");
    std::fs::write(voll.join("bleibt"), b"x").expect("file of the test");
    Echt.entfernen(&voll);
    assert!(voll.join("bleibt").is_file());
    let j = w.pfad().join("verbindung");
    junction(&j, &voll);
    Echt.entfernen(&j);
    assert!(std::fs::symlink_metadata(&j).is_err());
    assert!(voll.join("bleibt").is_file());
}

/// Step 8, the mark of loading of `pi`: only a regular file with exactly the value counts, and it is removed then; a folder,
/// a junction to a folder with such a file, another content and a missing file are no mark within the deadline, and they
/// stay.
#[test]
fn vm_pi_only_a_regular_file_with_the_value_is_the_mark() {
    use crate::ablauf_win::uebergabe::StarterSystem;
    let wert = "0123456789abcdef0123456789abcdef";
    let kurz = Duration::from_millis(300);
    let w = Wegwerf::neu("marke");
    let marke = w.pfad().join(format!("wb-gate-{wert}"));
    assert!(!Echt.marke_abwarten(&marke, wert, kurz));
    std::fs::write(&marke, wert).expect("file of the test");
    assert!(Echt.marke_abwarten(&marke, wert, kurz));
    assert!(std::fs::symlink_metadata(&marke).is_err());
    for anders in [format!("{wert}\n"), wert.to_uppercase(), String::new()] {
        std::fs::write(&marke, &anders).expect("file of the test");
        assert!(!Echt.marke_abwarten(&marke, wert, kurz), "{anders:?}");
        assert!(marke.is_file());
        std::fs::remove_file(&marke).expect("remove the file");
    }
    std::fs::create_dir(&marke).expect("folder of the test");
    assert!(!Echt.marke_abwarten(&marke, wert, kurz));
    assert!(marke.is_dir());
    std::fs::remove_dir(&marke).expect("remove the folder");
    let ziel = w.ordner("ziel");
    std::fs::write(ziel.join("x"), wert).expect("file of the test");
    junction(&marke, &ziel);
    assert!(!Echt.marke_abwarten(&marke, wert, kurz));
    assert!(ziel.join("x").is_file());
}

/// Step 8: a mark that comes during the wait counts; the wait ends at once then, not at the deadline.
#[test]
fn vm_pi_a_mark_during_the_wait_counts() {
    use crate::ablauf_win::uebergabe::StarterSystem;
    let wert = "fedcba9876543210fedcba9876543210";
    let w = Wegwerf::neu("marke-spaet");
    let marke = w.pfad().join(format!("wb-gate-{wert}"));
    let spaeter = marke.clone();
    let schreiber = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(&spaeter, wert).expect("file of the test");
    });
    let t0 = Instant::now();
    assert!(Echt.marke_abwarten(&marke, wert, Duration::from_secs(10)));
    assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
    schreiber.join().expect("writer of the test");
    assert!(std::fs::symlink_metadata(&marke).is_err());
}

/// Step 8, `eintrag_da`: only a missing path is free; a folder, a file and a junction, also one to a missing target, are
/// entries.
#[test]
fn vm_such_mcp_only_a_missing_dot_opencode_is_free() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let w = Wegwerf::neu("heim");
    let heim = w.pfad().join(".opencode");
    assert!(!Echt.eintrag_da(&heim));
    std::fs::create_dir(&heim).expect("folder of the test");
    assert!(Echt.eintrag_da(&heim));
    std::fs::remove_dir(&heim).expect("remove the folder");
    std::fs::write(&heim, b"").expect("file of the test");
    assert!(Echt.eintrag_da(&heim));
    std::fs::remove_file(&heim).expect("remove the file");
    let ziel = w.ordner("ziel");
    junction(&heim, &ziel);
    std::fs::remove_dir(&ziel).expect("remove the target");
    assert!(Echt.eintrag_da(&heim));
}

// ---- Step 8: the job of the starter and the hold file of the session folder (decision of the orchestrator, 13.12.2026) -------

/// The variable that makes [`vm_hilfe_starter_halten`] the second process of [`vm_starter_endet_mit_lauf`].
const STARTER_VARIABLE: &str = "LAUF_VM_STARTER";
/// The variable that makes [`vm_hilfe_agent_starten`] the starter of [`vm_hilfe_starter_halten`].
const AGENT_VARIABLE: &str = "LAUF_VM_AGENT";
/// The variable that makes [`vm_hilfe_halter_halten`] the second process of [`vm_verwaiste_sitzung_geht_beim_naechsten_start`]:
/// the path of the hold file.
const HALTER_VARIABLE: &str = "LAUF_VM_HALTER";

/// The test program with the one ignored case `name`, as a second process.
fn zweiter_prozess(name: &str) -> Command {
    let mut c = Command::new(std::env::current_exe().expect("own test program"));
    c.args([
        "--ignored",
        "--exact",
        &format!("sys::windows::tests_vm::{name}"),
        "--nocapture",
        "--test-threads=1",
    ]);
    c
}

/// Reads the lines of `aus` in a thread of its own until the pipe ends and sends each word after one of `marken` (also behind
/// the head of libtest on the same line) as `(mark, word)`.
fn marken_lesen(
    aus: std::process::ChildStdout,
    marken: &'static [&'static str],
) -> (
    std::sync::mpsc::Receiver<(String, String)>,
    std::thread::JoinHandle<()>,
) {
    let (melden, gemeldet) = std::sync::mpsc::channel();
    let leser = std::thread::spawn(move || {
        for z in std::io::BufReader::new(aus).lines().map_while(Result::ok) {
            let mut w = z.split_whitespace().rev();
            if let (Some(wert), Some(marke)) = (w.next(), w.next())
                && marken.contains(&marke)
            {
                let _ = melden.send((marke.to_owned(), wert.to_owned()));
            }
        }
    });
    (gemeldet, leser)
}

/// Whether the process `pid` has ended within `frist`, asked every 50 ms (`winsys::prozess_lebt`; no answer counts as living).
fn endet_binnen(pid: u32, frist: Duration) -> bool {
    let bis = Instant::now() + frist;
    loop {
        if winsys::prozess_lebt(pid) == Some(false) {
            return true;
        }
        if Instant::now() >= bis {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The starter of [`vm_hilfe_starter_halten`], not a test of its own: with [`AGENT_VARIABLE`] set it starts `PING.EXE` as its
/// child (the agent of the case, in the job of the starter as every child), writes `agent <pid>` on a line of its own and waits
/// for the child.
#[test]
#[ignore = "the starter of vm_starter_endet_mit_lauf; vm_hilfe_starter_halten starts it"]
fn vm_hilfe_agent_starten() {
    let Some(system) = std::env::var_os("SystemRoot") else {
        return;
    };
    if std::env::var_os(AGENT_VARIABLE).is_none() {
        return;
    }
    let mut ping = Command::new(Path::new(&system).join(r"System32\PING.EXE"))
        .args(["-n", "60", "127.0.0.1"])
        .stdout(Stdio::null())
        .spawn()
        .expect("the agent of the case");
    let mut aus = std::io::stdout().lock();
    writeln!(aus, "\nagent {}", ping.id()).expect("stdout");
    aus.flush().expect("stdout");
    drop(aus);
    let _ = ping.wait();
}

/// The second process of [`vm_starter_endet_mit_lauf`], not a test of its own: with [`STARTER_VARIABLE`] set it plays `lauf` and
/// starts the starter through [`Echt`] (`starter_starten`, the way of step 8): the test program as [`vm_hilfe_agent_starten`].
/// It writes `starter <pid>` on a line of its own and holds the starter until its standard input ends.
#[test]
#[ignore = "the second process of vm_starter_endet_mit_lauf; that case starts it"]
fn vm_hilfe_starter_halten() {
    use crate::ablauf_win::uebergabe::StarterSystem;
    if std::env::var_os(STARTER_VARIABLE).is_none() {
        return;
    }
    let programm = std::env::current_exe().expect("own test program");
    let mut argv = vec![programm.to_str().expect("path in UTF-8").to_owned()];
    argv.extend(
        [
            "--ignored",
            "--exact",
            "sys::windows::tests_vm::vm_hilfe_agent_starten",
            "--nocapture",
            "--test-threads=1",
        ]
        .map(str::to_owned),
    );
    let system = std::env::var("SystemRoot").expect("SystemRoot");
    let umgebung = [
        (AGENT_VARIABLE.to_owned(), "1".to_owned()),
        ("SystemRoot".to_owned(), system),
    ];
    let mut starter = Echt
        .starter_starten(
            &argv,
            &std::env::temp_dir(),
            &umgebung,
            std::env::var_os(STARTER_MARKE).map(|_| "0123456789abcdef0123456789abcdef"),
        )
        .expect("the starter in its job");
    let mut aus = std::io::stdout().lock();
    writeln!(aus, "\nstarter {}", starter.id()).expect("stdout");
    aus.flush().expect("stdout");
    drop(aus);
    let mut rest = String::new();
    let _ = std::io::stdin().read_line(&mut rest);
    Echt.starter_beenden(&mut starter);
}

/// Step 8 (decision of the orchestrator, 13.12.2026; in the VM on 13.12.2026 the starter and opencode outlived a hard end of
/// `lauf` by more than 5 s): a second process plays `lauf` and starts the starter through [`Echt`]; the starter starts an agent.
/// Once both run, the second process ends hard (`TerminateProcess`); within 1 s the starter and the agent have ended, with no
/// service that closes a job. Counter probe: both lived before the end of the second process. Without the job of the starter
/// (a plain `spawn`) both outlive it, as in the VM.
#[test]
fn vm_starter_endet_mit_lauf() {
    starter_endet_mit_lauf(false);
}

/// [`vm_starter_endet_mit_lauf`] for the start of `pi`, whose starter gets the channel of the mark
/// (`winsys::im_job_starten_mit_kanal`).
#[test]
fn vm_starter_mit_kanal_endet_mit_lauf() {
    starter_endet_mit_lauf(true);
}

/// With this variable [`vm_hilfe_starter_halten`] starts its starter with a mark.
const STARTER_MARKE: &str = "WB_LAUF_TEST_STARTER_MARKE";

#[allow(clippy::print_stderr)]
fn starter_endet_mit_lauf(mit_kanal: bool) {
    let mut zweiter = zweiter_prozess("vm_hilfe_starter_halten");
    if mit_kanal {
        zweiter.env(STARTER_MARKE, "1");
    }
    let mut zweiter = zweiter
        .env(STARTER_VARIABLE, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("second process");
    let (gemeldet, leser) = marken_lesen(
        zweiter.stdout.take().expect("stdout of the second process"),
        &["starter", "agent"],
    );
    let mut pids = std::collections::BTreeMap::new();
    let bis = Instant::now() + HILFE_FRIST;
    while pids.len() < 2 {
        let rest = bis.saturating_duration_since(Instant::now());
        let Ok((marke, wert)) = gemeldet.recv_timeout(rest) else {
            let _ = zweiter.kill();
            let _ = zweiter.wait();
            panic!(
                "vm_starter_endet_mit_lauf: no starter and agent within {HILFE_FRIST:?}: {pids:?}"
            );
        };
        pids.insert(marke, wert.parse::<u32>().expect("a pid"));
    }
    let (starter, agent) = (pids["starter"], pids["agent"]);
    assert_eq!(
        winsys::prozess_lebt(starter),
        Some(true),
        "the starter runs"
    );
    assert_eq!(winsys::prozess_lebt(agent), Some(true), "the agent runs");
    zweiter.kill().expect("hard end of the second process");
    let _ = zweiter.wait();
    let t0 = Instant::now();
    let starter_weg = endet_binnen(starter, Duration::from_secs(1));
    let agent_weg = endet_binnen(agent, Duration::from_secs(1));
    eprintln!(
        "vm_starter_endet_mit_lauf: GEMESSEN starter_weg={starter_weg} agent_weg={agent_weg} nach {} ms",
        t0.elapsed().as_millis()
    );
    assert!(starter_weg, "the starter outlived lauf");
    assert!(agent_weg, "the agent outlived lauf");
    // the pipe of the second process ends with the starter and the agent
    leser.join().expect("reader of the second process");
}

/// The second process of [`vm_verwaiste_sitzung_geht_beim_naechsten_start`], not a test of its own: with [`HALTER_VARIABLE`] set
/// it makes the hold file through [`Echt`] (`halter_anlegen`), writes [`MARKE_GEHALTEN`] on a line of its own and holds the
/// file until its standard input ends.
#[test]
#[ignore = "the second process of vm_verwaiste_sitzung_geht_beim_naechsten_start; that case starts it"]
fn vm_hilfe_halter_halten() {
    use crate::ablauf_win::sitzung::SitzungSystem;
    let Some(pfad) = std::env::var_os(HALTER_VARIABLE) else {
        return;
    };
    let halter = Echt
        .halter_anlegen(Path::new(&pfad))
        .expect("the hold file");
    let mut aus = std::io::stdout().lock();
    writeln!(aus, "\n{MARKE_GEHALTEN} 1").expect("stdout");
    aus.flush().expect("stdout");
    drop(aus);
    let mut rest = String::new();
    let _ = std::io::stdin().read_line(&mut rest);
    drop(halter);
}

/// The match at each start (decision of the orchestrator, 13.12.2026; in the VM the session folder of a hard end stayed, and a
/// second start of the same session ended with 73): a second process plays `lauf` and holds the hold file of `s-2`. While it
/// lives the check says `Belegt`, and the match leaves `s-2`. After its hard end the check says `Tot` within 5 s, and the match
/// removes `s-2` with all below it. Counter probes: `s-3` without a hold file stays (`Unklar`), and so does the folder of an
/// exit (`s-4+ausgang`), whose name has no form of a session.
#[test]
fn vm_verwaiste_sitzung_geht_beim_naechsten_start() {
    use crate::ablauf_win::sitzung::{HALTEDATEI, Haltezustand, SitzungSystem, verwaiste_raeumen};
    let w = Wegwerf::neu("abgleich");
    let sitzungen = w.eigen("sitzungen");
    // the folder of the conversations does not exist: a session folder without one goes all the same
    let gespraeche = w.0.join("gespraeche");
    let s2 = w.eigen(r"sitzungen\s-2");
    let s3 = w.eigen(r"sitzungen\s-3");
    let ausgang = w.eigen(r"sitzungen\s-4+ausgang");
    std::fs::write(s2.join("rest.txt"), b"x").expect("file of the test");
    let halt = s2.join(HALTEDATEI);
    assert_eq!(Echt.halter_pruefen(&halt), Haltezustand::Unklar);
    let mut zweiter = zweiter_prozess("vm_hilfe_halter_halten")
        .env(HALTER_VARIABLE, &halt)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("second process");
    let (gemeldet, leser) = marken_lesen(
        zweiter.stdout.take().expect("stdout of the second process"),
        &[MARKE_GEHALTEN],
    );
    if gemeldet.recv_timeout(HILFE_FRIST).is_err() {
        let _ = zweiter.kill();
        let _ = zweiter.wait();
        panic!(
            "vm_verwaiste_sitzung: the second process did not write `{MARKE_GEHALTEN}` within {HILFE_FRIST:?}"
        );
    }
    assert_eq!(Echt.halter_pruefen(&halt), Haltezustand::Belegt);
    verwaiste_raeumen(&Echt, &sitzungen, &gespraeche);
    assert!(s2.is_dir(), "a held session folder stays");
    zweiter.kill().expect("hard end of the second process");
    let _ = zweiter.wait();
    leser.join().expect("reader of the second process");
    let bis = Instant::now() + Duration::from_secs(5);
    while Echt.halter_pruefen(&halt) != Haltezustand::Tot {
        assert!(
            Instant::now() < bis,
            "the hold file stays held after the end"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    verwaiste_raeumen(&Echt, &sitzungen, &gespraeche);
    assert!(!s2.exists(), "the session folder of the ended start goes");
    assert!(s3.is_dir(), "a session folder without a hold file stays");
    assert!(ausgang.is_dir(), "the folder of an exit stays");
}

/// The conversation on real folders through [`Echt`]: it moves into the session folder with the rights of the container
/// and, after a hard end of its start (nobody holds the hold file), the match of the next start brings it back as an own folder
/// before the session folder goes. Counter probes: with a junction in it the session folder stays with it and the target of the
/// junction stays whole; once the junction is gone the next match finishes; the conversation of another session keeps its place.
#[test]
#[ignore = "VM only: rights of an app container on real folders"]
fn vm_gespraech_kommt_nach_hartem_ende_zurueck() {
    use crate::ablauf_win::sitzung::{
        HALTEDATEI, SitzungSystem, gespraech_holen, gespraechsweg, verwaiste_raeumen,
    };
    let sid = winsys::appcontainer_sid(&format!("wb.{}", "a1".repeat(16))).expect("SID");
    for ort in &crate::gespraech_win::ORTE {
        let w = Wegwerf::neu("gespraech-zurueck");
        let sitzungen = w.eigen("sitzungen");
        let gespraeche = w.eigen("gespraeche");
        for n in [r"gespraeche\s-2", r"gespraeche\s-3"] {
            w.eigen(n);
            let z = w.eigen(&format!(r"{n}\zustand"));
            std::fs::write(z.join("verlauf.jsonl"), n).expect("history");
        }
        let s2 = w.eigen(r"sitzungen\s-2");
        drop(
            Echt.halter_anlegen(&s2.join(HALTEDATEI))
                .expect("hold file"),
        );
        if ort.ordner != ort.gespraech {
            assert!(Echt.schreiber_anlegen(&s2.join(ort.ordner), &sid.text()));
        }
        let weg = gespraechsweg(&gespraeche, &sitzungen, "s-2", ort).expect("way");
        assert!(gespraech_holen(&Echt, &weg, &sid.text()), "{ort:?}");
        assert!(!Path::new(&weg.ruhe).exists());
        let dort = Path::new(&weg.ort);
        assert!(winsys::eigen_oeffnen(dort, winsys::Art::Ordner, false).is_err());
        // what the agent may leave: a junction to a folder of the person
        let person = w.ordner("person");
        std::fs::write(person.join("brief.txt"), b"x").expect("file of the person");
        junction(&dort.join("j"), &person);
        verwaiste_raeumen(&Echt, &sitzungen, &gespraeche);
        assert!(dort.join("verlauf.jsonl").is_file(), "{ort:?}");
        assert!(person.join("brief.txt").is_file());
        std::fs::remove_dir(dort.join("j")).expect("junction away");
        verwaiste_raeumen(&Echt, &sitzungen, &gespraeche);
        assert!(!s2.exists(), "{ort:?}");
        assert!(winsys::eigen_oeffnen(Path::new(&weg.ruhe), winsys::Art::Ordner, true).is_ok());
        for n in ["s-2", "s-3"] {
            assert_eq!(
                std::fs::read_to_string(gespraeche.join(n).join(r"zustand\verlauf.jsonl"))
                    .expect("history"),
                format!(r"gespraeche\{n}")
            );
        }
    }
}
