//! Step 7b against a stand-in: the arguments of the local route, the port of the ready line, and 69 for every fault, the cloud
//! route among them.

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use super::{Modellweg, modellweg_argumente, modellweg_starten, schein_ziehen, ziel_text};
use crate::ablauf_win::hilfe::{Ausfall, HilfeSystem};
use crate::fehler::Fehler;

const EINST: &str = r#"{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{"host":"api.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":true,"pfade":[{"methode":"GET","pfad":"/copilot_internal/*"}]}]},{"schluessel":"lokal-beispiel","art":"lokal","klasse":"kundendaten","ziel":"http://127.0.0.1:11434/v1","modell":"qwen3:8b","netzziele":[]},{"schluessel":"lokal-ohne","art":"lokal","klasse":"kundendaten","ziel":"https://modell.example:8443/v1","netzziele":[]}],"kunden":[{"schluessel":"k-beispiel","erlaubt":["lokal-beispiel"],"verboten":[]}],"kundendaten_an_cloud":{"vorgabe":"nie","freigaben":[]}}"#;

const PROGRAMM: &str = r"C:\Programme\Werkbank\modellweg.exe";
const PROTOKOLL: &str = r"C:\Daten\protokoll";
const SCHLUESSEL: &str = r"C:\Daten\k\lokal";
/// The ticket of the bytes 0 to 31 (`crate::schein`).
const SCHEIN: &str = "wbs_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

struct Attrappe {
    starts: RefCell<Vec<(String, Vec<String>, Duration)>>,
    umgebungen: RefCell<Vec<Vec<(String, String)>>>,
    antwort: Result<Vec<u8>, Ausfall>,
    zufall: Option<[u8; crate::schein::ZUFALL_BYTES]>,
}

impl Attrappe {
    fn mit(zeile: &str) -> Self {
        Attrappe {
            starts: RefCell::default(),
            umgebungen: RefCell::default(),
            antwort: Ok(zeile.as_bytes().to_vec()),
            zufall: Some([7; crate::schein::ZUFALL_BYTES]),
        }
    }
}

impl HilfeSystem for Attrappe {
    type Hilfe = &'static str;

    fn hilfe_starten(
        &self,
        programm: &Path,
        args: &[String],
        umgebung: &[(String, String)],
        frist: Duration,
    ) -> Result<(&'static str, Vec<u8>), Ausfall> {
        self.starts
            .borrow_mut()
            .push((programm.display().to_string(), args.to_vec(), frist));
        self.umgebungen.borrow_mut().push(umgebung.to_vec());
        self.antwort.clone().map(|z| ("modellweg", z))
    }
    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]> {
        self.zufall
    }
}

fn einst() -> einstellungen::Einstellungen {
    einstellungen::lesen(EINST.as_bytes()).expect("settings of the test")
}

fn mw<'a>(
    e: &'a einstellungen::Einstellungen,
    route: &'a str,
    schluessel: Option<&'a Path>,
) -> Modellweg<'a> {
    Modellweg {
        programm: Path::new(PROGRAMM),
        route: e.route(route).expect("route of the test"),
        route_name: route,
        start_modell: "start-modell",
        sitzung: "s1",
        protokoll: Path::new(PROTOKOLL),
        schluessel,
        schein: SCHEIN,
    }
}

#[test]
fn the_local_route_starts_the_model_path_and_gives_its_port() {
    let e = einst();
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    let (hilfe, port) =
        modellweg_starten(&s, &mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))).expect("7b");
    assert_eq!((hilfe, port), ("modellweg", 41001));
    let starts = s.starts.borrow().clone();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].0, PROGRAMM);
    assert_eq!(starts[0].2, Duration::from_secs(10));
    assert_eq!(
        starts[0].1,
        [
            "--betriebsart",
            "openai-lokal",
            "--sitzung",
            "s1",
            "--route",
            "lokal-beispiel",
            "--protokoll",
            PROTOKOLL,
            "--ziel",
            "http://127.0.0.1:11434/v1",
            "--modell",
            "qwen3:8b",
            "--schluessel-datei",
            SCHLUESSEL,
        ]
        .map(str::to_owned)
        .to_vec()
    );
    assert!(
        !starts[0]
            .1
            .iter()
            .any(|a| a == "--socket" || a == "--socket-rechte")
    );
}

#[test]
fn a_local_route_without_a_model_takes_the_model_of_the_start() {
    let e = einst();
    let args =
        modellweg_argumente(&mw(&e, "lokal-ohne", Some(Path::new(SCHLUESSEL)))).expect("args");
    let i = args.iter().position(|a| a == "--modell").expect("--modell");
    assert_eq!(args[i + 1], "start-modell");
    let i = args.iter().position(|a| a == "--ziel").expect("--ziel");
    assert_eq!(args[i + 1], "https://modell.example:8443/v1");
}

#[test]
fn the_cloud_route_ends_with_69_before_any_start() {
    let e = einst();
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    assert_eq!(
        modellweg_starten(&s, &mw(&e, "cloud-beispiel", Some(Path::new(SCHLUESSEL)))).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert!(s.starts.borrow().is_empty());
}

#[test]
fn without_a_key_file_nothing_starts() {
    let e = einst();
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    assert_eq!(
        modellweg_starten(&s, &mw(&e, "lokal-beispiel", None)).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert!(s.starts.borrow().is_empty());
}

#[test]
fn every_fault_of_the_start_is_69() {
    let e = einst();
    for antwort in [
        Err(Ausfall::Fehlt),
        Err(Ausfall::NichtBereit),
        Ok(br#"{"bereit":true}"#.to_vec()),
        Ok(br#"{"bereit":true,"port":0}"#.to_vec()),
    ] {
        let s = Attrappe {
            starts: RefCell::default(),
            umgebungen: RefCell::default(),
            zufall: None,
            antwort: antwort.clone(),
        };
        assert_eq!(
            modellweg_starten(&s, &mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))).err(),
            Some(Fehler::EinschlussFehlt),
            "{antwort:?}"
        );
        assert_eq!(s.starts.borrow().len(), 1);
    }
}

#[test]
fn the_text_of_a_target() {
    let e = einst();
    let ziel = e
        .route("lokal-ohne")
        .and_then(|r| r.ziel())
        .expect("target");
    assert_eq!(ziel_text(ziel), "https://modell.example:8443/v1");
}

#[test]
fn the_model_path_gets_the_ticket_only_in_its_one_variable_and_never_in_argv() {
    let e = einst();
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    modellweg_starten(&s, &mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))).expect("7b");
    assert_eq!(
        s.umgebungen.borrow().clone(),
        [vec![("WB_MODELLWEG_SCHEIN".to_owned(), SCHEIN.to_owned())]]
    );
    let starts = s.starts.borrow().clone();
    assert!(
        !starts[0].1.iter().any(|a| a.contains("wbs_")),
        "{starts:?}"
    );
    assert!(!starts[0].0.contains("wbs_"));
}

#[test]
fn a_ticket_out_of_form_starts_nothing_and_ends_with_69() {
    let e = einst();
    for schein in ["", "wbs_kurz", &SCHEIN[1..], format!("{SCHEIN}A").as_str()] {
        let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
        let m = Modellweg {
            schein,
            ..mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))
        };
        assert_eq!(
            modellweg_starten(&s, &m).err(),
            Some(Fehler::EinschlussFehlt),
            "{schein}"
        );
        assert!(s.starts.borrow().is_empty(), "{schein}");
    }
}

#[test]
fn the_ticket_of_the_run_comes_from_the_randomness_of_the_system() {
    let mut s = Attrappe::mit("");
    s.zufall = Some(std::array::from_fn(|i| u8::try_from(i).expect("below 32")));
    assert_eq!(schein_ziehen(&s).as_deref(), Ok(SCHEIN));
    s.zufall = Some([7; crate::schein::ZUFALL_BYTES]);
    let anderer = schein_ziehen(&s).expect("ticket");
    assert!(crate::schein::form(&anderer));
    assert_ne!(anderer, SCHEIN);
    assert!(s.starts.borrow().is_empty());
}

#[test]
fn without_randomness_there_is_no_ticket_and_the_start_ends_with_69() {
    let mut s = Attrappe::mit("");
    s.zufall = None;
    assert_eq!(schein_ziehen(&s), Err(Fehler::EinschlussFehlt));
}
