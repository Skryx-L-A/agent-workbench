//! Step 7b against a stand-in: the arguments of the local route, the port of the ready line, and 69 for every fault, the cloud
//! route among them.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::Duration;

use super::{
    AUSGANG_STELLEN, Ausgang, AusgangSystem, Bestand, Ca, MARKE, Modellweg, ausgang_starten,
    ca_kopie_anlegen, modellweg_argumente, modellweg_starten, schein_ziehen, sitzung_raeumen,
    ziel_text,
};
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
    eingaben: RefCell<Vec<Option<Vec<u8>>>>,
    antwort: Result<Vec<u8>, Ausfall>,
    zufall: Option<[u8; crate::schein::ZUFALL_BYTES]>,
}

impl Attrappe {
    fn mit(zeile: &str) -> Self {
        Attrappe {
            starts: RefCell::default(),
            umgebungen: RefCell::default(),
            eingaben: RefCell::default(),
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
        eingabe: Option<&[u8]>,
        frist: Duration,
    ) -> Result<(&'static str, Vec<u8>), Ausfall> {
        self.starts
            .borrow_mut()
            .push((programm.display().to_string(), args.to_vec(), frist));
        self.umgebungen.borrow_mut().push(umgebung.to_vec());
        self.eingaben.borrow_mut().push(eingabe.map(<[u8]>::to_vec));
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
        firma: None,
        projekt: None,
    }
}

// ---- The cost options of step 7b (contract `modellweg`, section 8a): the same as under Linux ------------------------------

/// The state of the level `firma` with the given values (`kosten.preise`, `kosten.mitschreiben`).
#[allow(clippy::needless_pass_by_value)]
fn firma_stand(firma: serde_json::Value) -> regelebenen::Stand {
    regelebenen::Stand::aus_wert(&serde_json::json!({
        "klassen": ["oeffentlich", "intern", "kundendaten"], "admins": [], "gruppen": {},
        "werte": {"firma": firma, "gruppen": {}, "nutzer": {}}
    }))
    .expect("state of the test")
}

/// A price for the model `qwen3:8b` of the route `lokal-beispiel` and for the model `start-modell` (the model of the start) of
/// the route `lokal-ohne`, which has no model of its own.
fn preise() -> serde_json::Value {
    serde_json::json!({"waehrung": "EUR", "einheit": 9, "routen": {
        "lokal-beispiel": [{"modell": "qwen3:8b", "preis_ein": 3000, "preis_aus": 15000}],
        "lokal-ohne": [{"modell": "start-modell", "preis_ein": 10, "preis_aus": 20}]}})
}

/// The arguments after `--schluessel-datei <datei>`, where the cost options stand.
fn nach_schluessel(args: &[String]) -> Vec<&str> {
    let i = args
        .iter()
        .position(|a| a == "--schluessel-datei")
        .expect("--schluessel-datei");
    args[i + 2..].iter().map(String::as_str).collect()
}

#[test]
fn the_price_of_the_firm_and_the_project_reach_the_model_path_after_the_key_file() {
    let e = einst();
    let firma = firma_stand(serde_json::json!({ "kosten.preise": preise() }));
    let m = Modellweg {
        firma: Some(&firma),
        projekt: Some("p-1"),
        ..mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))
    };
    let args = modellweg_argumente(&m).expect("args");
    assert_eq!(
        nach_schluessel(&args),
        [
            "--kosten-preis-ein",
            "3000",
            "--kosten-preis-aus",
            "15000",
            "--kosten-waehrung",
            "EUR",
            "--kosten-einheit",
            "9",
            "--projekt",
            "p-1"
        ]
    );
    // the start hands the same arguments to the helper
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    modellweg_starten(&s, &m).expect("7b");
    assert_eq!(s.starts.borrow()[0].1, args);
    // the price is no secret and the ticket stays out of the arguments
    assert!(!args.iter().any(|a| a.contains("wbs_")));
}

#[test]
fn the_price_of_a_local_route_without_a_model_uses_the_model_of_the_start() {
    let e = einst();
    let firma = firma_stand(serde_json::json!({ "kosten.preise": preise() }));
    let m = Modellweg {
        firma: Some(&firma),
        ..mw(&e, "lokal-ohne", Some(Path::new(SCHLUESSEL)))
    };
    let args = modellweg_argumente(&m).expect("args");
    assert_eq!(
        nach_schluessel(&args),
        [
            "--kosten-preis-ein",
            "10",
            "--kosten-preis-aus",
            "20",
            "--kosten-waehrung",
            "EUR",
            "--kosten-einheit",
            "9"
        ]
    );
}

#[test]
fn the_project_goes_without_a_price_and_no_cost_option_goes_without_both() {
    let e = einst();
    let schluessel = Some(Path::new(SCHLUESSEL));
    // no company default: no price
    let m = Modellweg {
        projekt: Some("p-1"),
        ..mw(&e, "lokal-beispiel", schluessel)
    };
    assert_eq!(
        nach_schluessel(&modellweg_argumente(&m).expect("args")),
        ["--projekt", "p-1"]
    );
    // a loaded company default without the price of this model: the project alone
    let andere = firma_stand(serde_json::json!({ "kosten.preise": {
        "waehrung": "EUR", "einheit": 9, "routen": {
            "lokal-beispiel": [{"modell": "qwen3:14b", "preis_ein": 1, "preis_aus": 2}]}}}));
    let m = Modellweg {
        firma: Some(&andere),
        projekt: Some("p-1"),
        ..mw(&e, "lokal-beispiel", schluessel)
    };
    assert_eq!(
        nach_schluessel(&modellweg_argumente(&m).expect("args")),
        ["--projekt", "p-1"]
    );
    // neither a price nor a project: the arguments end with the key file, as before
    let args = modellweg_argumente(&mw(&e, "lokal-beispiel", schluessel)).expect("args");
    assert_eq!(nach_schluessel(&args), Vec::<&str>::new());
    assert!(
        !args
            .iter()
            .any(|a| a.starts_with("--kosten") || a == "--projekt")
    );
}

#[test]
fn the_switch_off_and_an_invalid_level_give_no_price_but_keep_the_project() {
    let e = einst();
    for firma in [
        serde_json::json!({ "kosten.preise": preise(), "kosten.mitschreiben": false }),
        serde_json::json!({ "kosten.preise": preise(), "kosten.mitschreiben": "ja" }),
        serde_json::json!({}),
    ] {
        let stand = firma_stand(firma.clone());
        let m = Modellweg {
            firma: Some(&stand),
            projekt: Some("p-1"),
            ..mw(&e, "lokal-beispiel", Some(Path::new(SCHLUESSEL)))
        };
        assert_eq!(
            nach_schluessel(&modellweg_argumente(&m).expect("args")),
            ["--projekt", "p-1"],
            "{firma}"
        );
    }
}

/// The same inputs give the same cost options as the Linux step 7a: both take them from `optionen_der_firma`, so the Windows
/// arguments after the key file are exactly its answer for the model that the model path takes.
#[test]
fn windows_and_linux_take_the_cost_options_from_the_same_function() {
    let e = einst();
    let firma = firma_stand(serde_json::json!({ "kosten.preise": preise() }));
    for (route, modell, projekt) in [
        ("lokal-beispiel", "qwen3:8b", Some("p-1")),
        ("lokal-beispiel", "qwen3:8b", None),
        ("lokal-ohne", "start-modell", Some("p-2")),
    ] {
        let m = Modellweg {
            firma: Some(&firma),
            projekt,
            ..mw(&e, route, Some(Path::new(SCHLUESSEL)))
        };
        let args = modellweg_argumente(&m).expect("args");
        let linux = crate::kostenoptionen::optionen_der_firma(Some(&firma), route, modell, projekt);
        assert_eq!(
            nach_schluessel(&args),
            linux.iter().map(String::as_str).collect::<Vec<_>>(),
            "{route}"
        );
    }
}

#[test]
fn a_cloud_route_takes_no_cost_options_and_starts_nothing() {
    let e = einst();
    let firma = firma_stand(serde_json::json!({ "kosten.preise": preise() }));
    let m = Modellweg {
        firma: Some(&firma),
        projekt: Some("p-1"),
        ..mw(&e, "cloud-beispiel", Some(Path::new(SCHLUESSEL)))
    };
    assert_eq!(modellweg_argumente(&m), None);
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
            eingaben: RefCell::default(),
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

// ---- Step 7b of a cloud route: the exit ------------------------------------------------------------------------------------

/// The session folder of the exit in these tests.
const SITZUNGEN: &str = r"C:\Daten\sitzungen";
/// The folder of the app container of the tests.
const AC: &str = r"C:\AC";
/// The folder of the exit of the session `s1`, next to its session folder.
const ORDNER: &str = r"C:\Daten\sitzungen\s1+ausgang";
/// The bytes of the CA of the stand-in: no key material.
const CA_SCHLUESSEL: &[u8] = b"schluessel der attrappe";
const CA_ZERTIFIKAT: &[u8] = b"zertifikat der attrappe";
const AC_SID: &str = "S-1-15-2-1-2-3-4-5-6-7";

/// A stand-in of the exit: the helper start of [`Attrappe`] and the calls of [`AusgangSystem`], each written into `spur`
/// without the bytes of the CA. `fehlt` names the call that fails, by its word or by the end of its path. `liegt` holds the
/// entries on the disk (folders and files, by path), `gehalten` the marks a living process holds open.
struct Ausgangsattrappe {
    hilfe: Attrappe,
    spur: RefCell<Vec<String>>,
    inhalte: RefCell<Vec<(String, Vec<u8>)>>,
    fehlt: Option<&'static str>,
    liegt: RefCell<BTreeSet<String>>,
    gehalten: RefCell<Vec<(String, Weak<()>)>>,
    /// The entries of `liegt` that are no file of the own user (a folder, a reparse point, an entry of another owner); every
    /// other entry of `liegt` counts as a regular file of the own user ([`AusgangSystem::bestand`]).
    fremd: RefCell<BTreeSet<String>>,
    /// An entry that appears on the disk right after the next removal of the file of this path: the file that another process
    /// makes between the removal and the new file.
    nach_loeschen: RefCell<Option<String>>,
}

impl Ausgangsattrappe {
    fn mit(zeile: &str) -> Self {
        Ausgangsattrappe {
            hilfe: Attrappe::mit(zeile),
            spur: RefCell::default(),
            inhalte: RefCell::default(),
            fehlt: None,
            liegt: RefCell::new([SITZUNGEN.to_owned(), AC.to_owned()].into()),
            gehalten: RefCell::default(),
            fremd: RefCell::default(),
            nach_loeschen: RefCell::default(),
        }
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }

    fn liegt(&self) -> BTreeSet<String> {
        self.liegt.borrow().clone()
    }

    /// The entries of the disk before any call: the folders of the sessions and the container alone.
    fn leer() -> BTreeSet<String> {
        [SITZUNGEN.to_owned(), AC.to_owned()].into()
    }

    /// Lays the entries `pfade` on the disk, without a line in `spur`.
    fn legen(&self, pfade: &[String]) {
        self.liegt.borrow_mut().extend(pfade.iter().cloned());
    }

    fn gehalten(&self, pfad: &str) -> bool {
        self.gehalten
            .borrow()
            .iter()
            .any(|(p, w)| p == pfad && w.strong_count() > 0)
    }

    /// A new entry `pfad` below an existing folder, never over an existing entry.
    fn neu(&self, pfad: &str) -> bool {
        let mut liegt = self.liegt.borrow_mut();
        let eltern = pfad.rsplit_once('\\').map_or("", |(e, _)| e);
        liegt.contains(eltern) && liegt.insert(pfad.to_owned())
    }
}

impl HilfeSystem for Ausgangsattrappe {
    type Hilfe = &'static str;

    fn hilfe_starten(
        &self,
        programm: &Path,
        args: &[String],
        umgebung: &[(String, String)],
        eingabe: Option<&[u8]>,
        frist: Duration,
    ) -> Result<(&'static str, Vec<u8>), Ausfall> {
        self.spur.borrow_mut().push("start".to_owned());
        self.hilfe
            .hilfe_starten(programm, args, umgebung, eingabe, frist)
    }
    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]> {
        self.hilfe.schein_zufall()
    }
}

impl AusgangSystem for Ausgangsattrappe {
    fn ca_erzeugen(&self, hosts: &[&str], sitzung: &str) -> Option<Ca> {
        self.spur
            .borrow_mut()
            .push(format!("ca {} {sitzung}", hosts.join(",")));
        (self.fehlt != Some("ca")).then(|| Ca {
            schluessel: CA_SCHLUESSEL.to_vec(),
            zertifikat: CA_ZERTIFIKAT.to_vec(),
        })
    }
    fn ordner_anlegen(&self, pfad: &Path) -> bool {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("ordner {pfad}"));
        self.fehlt != Some("ordner") && self.neu(&pfad)
    }
    fn datei_anlegen(&self, pfad: &Path, inhalt: &[u8], leser: Option<&str>) -> bool {
        let pfad = pfad.display().to_string();
        self.spur
            .borrow_mut()
            .push(format!("datei {pfad} {}", leser.unwrap_or("-")));
        self.inhalte
            .borrow_mut()
            .push((pfad.clone(), inhalt.to_vec()));
        !self.fehlt.is_some_and(|f| pfad.ends_with(f)) && self.neu(&pfad)
    }
    fn datei_loeschen(&self, pfad: &Path) -> bool {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("loeschen {pfad}"));
        if self.fehlt == Some("loeschen") || self.gehalten(&pfad) {
            return false;
        }
        self.liegt.borrow_mut().remove(&pfad);
        if self.nach_loeschen.borrow().as_deref() == Some(pfad.as_str()) {
            self.liegt.borrow_mut().insert(pfad);
        }
        true
    }

    type Marke = Rc<()>;

    fn marke_anlegen(&self, pfad: &Path) -> Option<Rc<()>> {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("marke {pfad}"));
        if self.fehlt == Some("marke") || !self.neu(&pfad) {
            return None;
        }
        let marke = Rc::new(());
        self.gehalten
            .borrow_mut()
            .push((pfad, Rc::downgrade(&marke)));
        Some(marke)
    }
    fn ordner_loeschen(&self, pfad: &Path) -> bool {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("ordner-weg {pfad}"));
        let innen = format!("{pfad}\\");
        let mut liegt = self.liegt.borrow_mut();
        if liegt.iter().any(|p| p.starts_with(&innen)) {
            return false;
        }
        liegt.remove(&pfad);
        true
    }
    fn bestand(&self, pfad: &Path) -> Bestand {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("bestand {pfad}"));
        if !self.liegt.borrow().contains(&pfad) {
            Bestand::Keiner
        } else if self.fremd.borrow().contains(&pfad) {
            Bestand::Anderes
        } else {
            Bestand::EigeneDatei
        }
    }
    fn eintraege(&self, pfad: &Path) -> Option<Vec<String>> {
        let pfad = pfad.display().to_string();
        self.spur.borrow_mut().push(format!("eintraege {pfad}"));
        let innen = format!("{pfad}\\");
        let liegt = self.liegt.borrow();
        liegt.contains(&pfad).then(|| {
            liegt
                .iter()
                .filter_map(|p| p.strip_prefix(&innen))
                .filter(|rest| !rest.contains('\\'))
                .map(str::to_owned)
                .collect()
        })
    }
}

fn ausgang<'a>(e: &'a einstellungen::Einstellungen, route: &'a str) -> Ausgang<'a> {
    Ausgang {
        programm: Path::new(PROGRAMM),
        route: e.route(route).expect("route of the test"),
        route_name: route,
        sitzung: "s1",
        protokoll: Path::new(PROTOKOLL),
        sitzungen: Path::new(SITZUNGEN),
        ca_zulassung: "zugelassen",
        schein: SCHEIN,
    }
}

/// The calls of a start of the exit without a fault, in their order.
fn ausgang_spur() -> Vec<String> {
    [
        format!("eintraege {SITZUNGEN}"),
        format!("ordner {ORDNER}"),
        format!(r"marke {ORDNER}\lauf.marke"),
        format!(r"datei {ORDNER}\zielliste.json -"),
        "ca api.cloud.example s1".to_owned(),
        format!(r"datei {ORDNER}\ca.crt -"),
        "start".to_owned(),
    ]
    .to_vec()
}

/// The calls of the removal of the session folder [`ORDNER`]: its files, the mark last, then the folder.
fn raeumen_spur() -> Vec<String> {
    [
        format!(r"loeschen {ORDNER}\ca.crt"),
        format!(r"loeschen {ORDNER}\zielliste.json"),
        format!(r"loeschen {ORDNER}\lauf.marke"),
        format!("ordner-weg {ORDNER}"),
    ]
    .to_vec()
}

#[test]
fn the_cloud_route_starts_the_exit_with_its_list_and_its_ca_and_the_key_only_in_its_standard_input()
{
    let e = einst();
    let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
    let g = ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).expect("7b");
    assert_eq!((g.hilfe, g.port), ("modellweg", 41002));
    assert!(
        g.ca_zertifikat == CA_ZERTIFIKAT,
        "the certificate of the CA"
    );
    assert_eq!(s.spur(), ausgang_spur());
    let starts = s.hilfe.starts.borrow().clone();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].0, PROGRAMM);
    assert_eq!(starts[0].2, Duration::from_secs(10));
    assert_eq!(
        starts[0].1,
        [
            "--betriebsart",
            "kopf-einsetzen",
            "--sitzung",
            "s1",
            "--route",
            "cloud-beispiel",
            "--protokoll",
            PROTOKOLL,
            "--zielliste",
            r"C:\Daten\sitzungen\s1+ausgang\zielliste.json",
            "--ca-schluessel",
            "-",
            "--ca-zertifikat",
            r"C:\Daten\sitzungen\s1+ausgang\ca.crt",
        ]
        .map(str::to_owned)
        .to_vec()
    );
    // the ticket only in its one variable, never in argv or in a file
    assert_eq!(
        s.hilfe.umgebungen.borrow().clone(),
        [vec![("WB_MODELLWEG_SCHEIN".to_owned(), SCHEIN.to_owned())]]
    );
    assert!(!starts[0].1.iter().any(|a| a.contains("wbs_")));
    assert!(
        !s.inhalte
            .borrow()
            .iter()
            .any(|(_, i)| String::from_utf8_lossy(i).contains("wbs_"))
    );
    // the list of the route, as under Unix; the key and the certificate of the CA as they came
    let inhalte = s.inhalte.borrow().clone();
    let route = e.route("cloud-beispiel").expect("route of the test");
    assert_eq!(
        inhalte[0],
        (
            format!(r"{ORDNER}\zielliste.json"),
            crate::ziele::text(&crate::ziele::ziele(route), "zugelassen").into_bytes()
        )
    );
    assert!(inhalte.len() == 2 && inhalte[1].1 == CA_ZERTIFIKAT);
    // the key goes only into the standard input of the exit: no file, no line of the trace names it
    assert!(
        *s.hilfe.eingaben.borrow() == [Some(CA_SCHLUESSEL.to_vec())],
        "the key in the standard input"
    );
    assert!(!inhalte.iter().any(|(_, i)| i == CA_SCHLUESSEL));
    assert!(!s.spur().iter().any(|z| z.contains("ca.key")));
    assert!(!s.liegt().iter().any(|p| p.ends_with("ca.key")));
}

#[test]
fn every_fault_of_the_exit_is_69_and_its_session_folder_goes() {
    let e = einst();
    let voll = ausgang_spur();
    // (the failing call, the calls of the start up to it, whether the folder goes in full)
    for (fehlt, bis, raeumen) in [
        ("ordner", 2, false),
        ("marke", 3, false),
        ("zielliste.json", 4, true),
        ("ca", 5, true),
        ("ca.crt", 6, true),
    ] {
        let s = Ausgangsattrappe {
            fehlt: Some(fehlt),
            ..Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#)
        };
        assert_eq!(
            ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
            Some(Fehler::EinschlussFehlt),
            "{fehlt}"
        );
        let mut soll = voll[..bis].to_vec();
        if fehlt == "marke" {
            soll.push(format!("ordner-weg {ORDNER}"));
        }
        if raeumen {
            soll.extend(raeumen_spur());
        }
        assert_eq!(s.spur(), soll, "{fehlt}");
        assert_eq!(s.liegt(), Ausgangsattrappe::leer(), "{fehlt}");
    }
    // a removal that fails leaves the folder with its mark, so the next start finds it
    let s = Ausgangsattrappe {
        fehlt: Some("loeschen"),
        ..Ausgangsattrappe::mit("")
    };
    assert_eq!(
        ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert!(s.liegt().contains(&format!(r"{ORDNER}\{MARKE}")));
    for antwort in [
        Err(Ausfall::Fehlt),
        Err(Ausfall::NichtBereit),
        Ok(br#"{"bereit":true}"#.to_vec()),
        Ok(br#"{"bereit":true,"port":0}"#.to_vec()),
    ] {
        let s = Ausgangsattrappe::mit("");
        let s = Ausgangsattrappe {
            hilfe: Attrappe {
                antwort: antwort.clone(),
                ..Attrappe::mit("")
            },
            ..s
        };
        assert_eq!(
            ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
            Some(Fehler::EinschlussFehlt),
            "{antwort:?}"
        );
        let mut soll = voll.clone();
        soll.extend(raeumen_spur());
        assert_eq!(s.spur(), soll, "{antwort:?}");
        assert_eq!(s.liegt(), Ausgangsattrappe::leer(), "{antwort:?}");
    }
}

/// Settings whose cloud route has a target in the subdomain form, no target, or one target over the limit.
fn ziel_grenzfaelle() -> Vec<String> {
    let mut texte = vec![EINST.replace("api.cloud.example", "*.cloud.example")];
    for n in [0, crate::ziele::ZIELE_MAX + 1] {
        let ziele: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    r#"{{"host":"z{i}.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{{"methode":"GET","pfad":"/a"}}]}}"#
                )
            })
            .collect();
        texte.push(format!(
            r#"{{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{}]}}],"kunden":[],"kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#,
            ziele.join(",")
        ));
    }
    texte
}

/// The place of a fault of step 7b (contract windows-einschluss, addendum "Stelle in Schritt 7b"): every fault names its
/// word of [`AUSGANG_STELLEN`] after `stelle=`, the code stays 69 and the text before the annex stays; the line carries no path
/// and no ticket. Every word is reached by one case here.
#[test]
fn every_fault_of_the_exit_names_its_place() {
    let e = einst();
    let stelle = |f: Option<Fehler>| {
        let f = f.expect("a fault");
        assert_eq!(f, Fehler::EinschlussFehlt);
        assert_eq!(f.exitcode(), 69);
        let u = f.ursache().expect("a cause");
        assert_eq!(u.schritt.kennung(), "7b.ausgang");
        assert_eq!(u.os, None);
        let wort = u.stelle.expect("a place");
        assert_eq!(
            f.zeile(),
            format!(
                "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=7b.ausgang, stelle={wort})\n"
            )
        );
        for nie in [SCHEIN, PROGRAMM, SITZUNGEN, r"C:\"] {
            assert!(!f.zeile().contains(nie), "{nie}");
        }
        wort
    };
    let mut gesehen = Vec::new();
    let mut fall = |wort: &str, f: Option<Fehler>| {
        assert_eq!(stelle(f), wort);
        gesehen.push(wort.to_owned());
    };
    let gut = r#"{"bereit":true,"port":41002}"#;
    fall(
        "route",
        ausgang_starten(&Ausgangsattrappe::mit(gut), &ausgang(&e, "lokal-beispiel")).err(),
    );
    // a target in the subdomain form, no target, one target over the limit: each the settings accept ends at "ziele"
    let texte = ziel_grenzfaelle();
    let mut ziele_gesehen = 0;
    for text in texte {
        let Ok(z) = einstellungen::lesen(text.as_bytes()) else {
            continue;
        };
        fall(
            "ziele",
            ausgang_starten(&Ausgangsattrappe::mit(gut), &ausgang(&z, "cloud-beispiel")).err(),
        );
        ziele_gesehen += 1;
    }
    assert!(ziele_gesehen > 0, "no settings reach the place ziele");
    let a = Ausgang {
        schein: "wbs_kurz",
        ..ausgang(&e, "cloud-beispiel")
    };
    fall(
        "schein",
        ausgang_starten(&Ausgangsattrappe::mit(gut), &a).err(),
    );
    for (fehlt, wort) in [
        ("ordner", "ordner"),
        ("marke", "marke"),
        ("zielliste.json", "zielliste"),
        ("ca", "ca"),
        ("ca.crt", "ca_datei"),
    ] {
        let s = Ausgangsattrappe {
            fehlt: Some(fehlt),
            ..Ausgangsattrappe::mit(gut)
        };
        fall(
            wort,
            ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
        );
    }
    for (antwort, wort) in [
        (Err(Ausfall::Fehlt), "programm"),
        (Err(Ausfall::NichtBereit), "bereit"),
        (Ok(br#"{"bereit":true}"#.to_vec()), "bereit"),
        (Ok(br#"{"bereit":true,"port":0}"#.to_vec()), "bereit"),
    ] {
        let s = Ausgangsattrappe {
            hilfe: Attrappe {
                antwort,
                ..Attrappe::mit("")
            },
            ..Ausgangsattrappe::mit("")
        };
        fall(
            wort,
            ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
        );
    }
    gesehen.sort();
    gesehen.dedup();
    let mut alle: Vec<String> = AUSGANG_STELLEN.iter().map(|w| (*w).to_owned()).collect();
    alle.sort();
    assert_eq!(gesehen, alle);
    for w in AUSGANG_STELLEN {
        assert!(
            w.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
            "{w}"
        );
    }
}

/// The exit that ends before its ready line (contract windows-einschluss, addendum "Stelle in Schritt 7b"; decision of the
/// orchestrator, 12.12.2026): the place `bereit` carries its exit code after `rc=`, the code stays 69 and its folder goes. An
/// exit that still ran at the limit keeps the line of before. A key that cannot be written into the standard input names the
/// exit code of an exit that ended, of one that still runs not. The line carries no path, no ticket and no key.
#[test]
fn an_exit_that_ends_before_its_ready_line_names_its_exit_code() {
    let e = einst();
    let anfang =
        "lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt=7b.ausgang, stelle=bereit";
    let faelle = [
        // ended before its ready line, as the exit in its step 3 without a holder (75) or after a refusal (78); also a key that
        // could not be written because the exit had ended
        (Ausfall::Beendet(75), format!("{anfang}, rc=75)\n")),
        (Ausfall::beim_ende(Some(78)), format!("{anfang}, rc=78)\n")),
        // a crash of Windows, as the unsigned number
        (
            Ausfall::beim_ende(Some(-1_073_741_819)),
            format!("{anfang}, rc=3221225477)\n"),
        ),
        // ran up to the limit without a ready line and without an end, or still ran after a key that could not be written
        (Ausfall::NichtBereit, format!("{anfang})\n")),
        (Ausfall::beim_ende(None), format!("{anfang})\n")),
    ];
    for (ausfall, soll) in faelle {
        let s = Ausgangsattrappe {
            hilfe: Attrappe {
                antwort: Err(ausfall),
                ..Attrappe::mit("")
            },
            ..Ausgangsattrappe::mit("")
        };
        let f = ausgang_starten(&s, &ausgang(&e, "cloud-beispiel"))
            .err()
            .expect("a fault");
        assert_eq!((f.exitcode(), f.zeile()), (69, soll), "{ausfall:?}");
        assert_eq!(f, Fehler::EinschlussFehlt);
        assert!(f.zeile().is_ascii() && f.zeile().len() <= 200);
        for nie in [SCHEIN, PROGRAMM, SITZUNGEN, r"C:\"] {
            assert!(!f.zeile().contains(nie), "{nie}");
        }
        assert!(!f.zeile().contains("schluessel der attrappe"));
        // the key went into the standard input, and the folder of the exit is gone
        assert_eq!(
            *s.hilfe.eingaben.borrow(),
            [Some(CA_SCHLUESSEL.to_vec())],
            "{ausfall:?}"
        );
        assert_eq!(s.liegt(), Ausgangsattrappe::leer(), "{ausfall:?}");
    }
}

/// The end of a session leaves nothing: the session folder with its list, its certificate and its mark, and the copy of the CA
/// in the folder of the container go; before the end they lie there, and the held mark cannot be removed.
#[test]
fn the_end_of_a_session_removes_its_folder_and_the_copy_of_its_ca() {
    let e = einst();
    let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
    let mut g = ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).expect("7b");
    let kopie = ca_kopie_anlegen(&s, AC, "s1", AC_SID, &g.ca_zertifikat).expect("copy");
    g.reste.ca_kopie = Some(kopie.clone());
    let marke = format!(r"{ORDNER}\{MARKE}");
    let mut waehrend = Ausgangsattrappe::leer();
    waehrend.extend([
        ORDNER.to_owned(),
        marke.clone(),
        format!(r"{ORDNER}\zielliste.json"),
        format!(r"{ORDNER}\ca.crt"),
        kopie.clone(),
    ]);
    assert_eq!(s.liegt(), waehrend);
    // while the session lives, its mark holds
    assert!(!s.datei_loeschen(Path::new(&marke)));
    assert!(sitzung_raeumen(&s, g.reste));
    assert_eq!(s.liegt(), Ausgangsattrappe::leer());
    let spur = s.spur();
    let mut soll = raeumen_spur();
    soll.push(format!("loeschen {kopie}"));
    assert_eq!(spur[spur.len() - soll.len()..], soll);
}

/// The next cloud start removes the folder of an ended session (its mark can be removed) with its key, and leaves the folder of
/// a living session (its mark is held) and a folder without a mark as they are.
#[test]
fn the_next_start_removes_an_ended_session_and_leaves_a_living_one_and_every_session_folder() {
    let e = einst();
    let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
    let ordner = |n: &str| format!(r"{SITZUNGEN}\{n}");
    let dateien = |n: &str| -> Vec<String> {
        let o = ordner(n);
        [
            o.clone(),
            format!(r"{o}\{MARKE}"),
            format!(r"{o}\ca.crt"),
            format!(r"{o}\zielliste.json"),
        ]
        .to_vec()
    };
    s.legen(&dateien("s-7+ausgang"));
    s.legen(&dateien("s-8+ausgang"));
    // a session folder of a harness (no `+ausgang`), even with a free mark in it, and an entry of the bare ending are never
    // the exit's
    let fremd: Vec<String> = [ordner("fremd"), format!(r"{}\ca.key", ordner("fremd"))]
        .into_iter()
        .chain(dateien("s-9"))
        .chain(dateien("+ausgang"))
        .collect();
    s.legen(&fremd);
    let lebt = Rc::new(());
    s.gehalten.borrow_mut().push((
        format!(r"{}\{MARKE}", ordner("s-8+ausgang")),
        Rc::downgrade(&lebt),
    ));
    let g = ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).expect("7b");
    let liegt = s.liegt();
    for p in dateien("s-7+ausgang") {
        assert!(!liegt.contains(&p), "{p}");
    }
    for p in dateien("s-8+ausgang").iter().chain(&fremd) {
        assert!(liegt.contains(p), "{p}");
    }
    assert!(liegt.contains(ORDNER));
    drop(lebt);
    assert!(sitzung_raeumen(&s, g.reste));
    // once the living session has ended, the next start removes its folder as well
    let g = ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).expect("7b");
    for p in dateien("s-8+ausgang") {
        assert!(!s.liegt().contains(&p), "{p}");
    }
    assert!(sitzung_raeumen(&s, g.reste));
    let mut soll = Ausgangsattrappe::leer();
    soll.extend(fremd);
    assert_eq!(s.liegt(), soll);
}

#[test]
fn no_exit_without_a_cloud_route_a_target_list_or_a_ticket() {
    let e = einst();
    // a local route never starts the exit
    let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
    assert_eq!(
        ausgang_starten(&s, &ausgang(&e, "lokal-beispiel")).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert_eq!(s.spur(), Vec::<String>::new());
    // a ticket out of form
    for schein in ["", "wbs_kurz", &SCHEIN[1..]] {
        let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
        let a = Ausgang {
            schein,
            ..ausgang(&e, "cloud-beispiel")
        };
        assert_eq!(ausgang_starten(&s, &a).err(), Some(Fehler::EinschlussFehlt));
        assert!(s.spur().is_empty(), "{schein}");
    }
    // a target in the subdomain form, no target, and one target over the limit; a count the settings refuse decides nothing
    let unter = EINST.replace("api.cloud.example", "*.cloud.example");
    let mut texte = vec![unter];
    for n in [0, crate::ziele::ZIELE_MAX + 1] {
        let ziele: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    r#"{{"host":"z{i}.cloud.example","port":443,"zugriff":"kopf-einsetzen","schluessel":false,"pfade":[{{"methode":"GET","pfad":"/a"}}]}}"#
                )
            })
            .collect();
        texte.push(format!(
            r#"{{"fassung":2,"klassen":["oeffentlich","intern","kundendaten"],"vorgabestufe":"kundendaten","routen":[{{"schluessel":"cloud-beispiel","art":"cloud","klasse":"intern","netzziele":[{}]}}],"kunden":[],"kundendaten_an_cloud":{{"vorgabe":"nie","freigaben":[]}}}}"#,
            ziele.join(",")
        ));
    }
    for text in texte {
        let Ok(e) = einstellungen::lesen(text.as_bytes()) else {
            continue;
        };
        let s = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
        assert_eq!(
            ausgang_starten(&s, &ausgang(&e, "cloud-beispiel")).err(),
            Some(Fehler::EinschlussFehlt),
            "{text}"
        );
        assert!(s.spur().is_empty(), "{text}");
    }
}

#[test]
fn the_copy_of_the_ca_is_read_only_for_the_container_and_carries_no_key() {
    let s = Ausgangsattrappe::mit("");
    let pfad = ca_kopie_anlegen(&s, r"C:\AC", "s1", AC_SID, CA_ZERTIFIKAT).expect("copy");
    assert_eq!(pfad, r"C:\AC\wb-ca-s1.pem");
    assert_eq!(s.spur(), [format!(r"datei C:\AC\wb-ca-s1.pem {AC_SID}")]);
    assert_eq!(s.inhalte.borrow()[0].1, CA_ZERTIFIKAT);
    let s = Ausgangsattrappe {
        fehlt: Some(".pem"),
        ..Ausgangsattrappe::mit("")
    };
    assert_eq!(
        ca_kopie_anlegen(&s, r"C:\AC", "s1", AC_SID, CA_ZERTIFIKAT),
        Err(Fehler::EinschlussFehlt)
    );
}

/// The line of the fault of step 8 of the copy of the CA: 69 with the step `8.ca_kopie`.
fn ist_fehler_der_kopie(f: &Fehler) -> bool {
    f.exitcode() == 69 && f.zeile().contains("(schritt=8.ca_kopie)")
}

const KOPIE: &str = r"C:\AC\wb-ca-s1.pem";

#[test]
fn a_copy_of_the_same_number_that_lies_there_is_replaced_by_a_new_file_with_the_list_of_the_product()
 {
    let s = Ausgangsattrappe::mit("");
    s.legen(&[KOPIE.to_owned()]);
    let pfad = ca_kopie_anlegen(&s, AC, "s1", AC_SID, CA_ZERTIFIKAT).expect("copy");
    assert_eq!(pfad, KOPIE);
    // the first try of the new file fails on the entry, then the judgement, the removal and the new file with the same call as
    // for a new copy (never over an entry, the reader of the container): nothing writes into the old file
    assert_eq!(
        s.spur(),
        [
            format!("datei {KOPIE} {AC_SID}"),
            format!("bestand {KOPIE}"),
            format!("loeschen {KOPIE}"),
            format!("datei {KOPIE} {AC_SID}"),
        ]
    );
    assert!(s.liegt().contains(KOPIE));
    assert_eq!(s.inhalte.borrow().len(), 2);
    assert_eq!(
        s.inhalte.borrow()[1],
        (KOPIE.to_owned(), CA_ZERTIFIKAT.to_vec())
    );
}

#[test]
fn a_folder_a_reparse_point_and_an_entry_of_another_owner_stay_and_give_69() {
    for art in ["ordner", "umlenkung", "fremder besitzer"] {
        let s = Ausgangsattrappe::mit("");
        s.legen(&[KOPIE.to_owned()]);
        s.fremd.borrow_mut().insert(KOPIE.to_owned());
        let fehler = ca_kopie_anlegen(&s, AC, "s1", AC_SID, CA_ZERTIFIKAT).expect_err(art);
        assert!(ist_fehler_der_kopie(&fehler), "{art}: {}", fehler.zeile());
        // judged, but never removed and never made new
        assert_eq!(
            s.spur(),
            [
                format!("datei {KOPIE} {AC_SID}"),
                format!("bestand {KOPIE}")
            ],
            "{art}"
        );
        assert!(s.liegt().contains(KOPIE), "{art}");
    }
}

#[test]
fn a_file_that_appears_between_the_removal_and_the_new_file_gives_69() {
    let s = Ausgangsattrappe::mit("");
    s.legen(&[KOPIE.to_owned()]);
    *s.nach_loeschen.borrow_mut() = Some(KOPIE.to_owned());
    let fehler = ca_kopie_anlegen(&s, AC, "s1", AC_SID, CA_ZERTIFIKAT).expect_err("copy");
    assert!(ist_fehler_der_kopie(&fehler), "{}", fehler.zeile());
    // the second new file ran into the entry that came meanwhile, and nothing was removed a second time
    assert_eq!(
        s.spur(),
        [
            format!("datei {KOPIE} {AC_SID}"),
            format!("bestand {KOPIE}"),
            format!("loeschen {KOPIE}"),
            format!("datei {KOPIE} {AC_SID}"),
        ]
    );
    assert!(s.liegt().contains(KOPIE));
}

#[test]
fn a_copy_that_cannot_be_removed_and_a_name_that_is_no_name_of_a_session_give_69() {
    // the removal fails (for example a file that a process holds open)
    let s = Ausgangsattrappe {
        fehlt: Some("loeschen"),
        ..Ausgangsattrappe::mit("")
    };
    s.legen(&[KOPIE.to_owned()]);
    let fehler = ca_kopie_anlegen(&s, AC, "s1", AC_SID, CA_ZERTIFIKAT).expect_err("copy");
    assert!(ist_fehler_der_kopie(&fehler));
    assert!(s.liegt().contains(KOPIE));
    // a name with a separator, a stream, the mark of a folder of an exit, a capital or nothing is never replaced
    for sitzung in ["", "a\\b", "a:b", "a+b", "S1", "a/b"] {
        let s = Ausgangsattrappe::mit("");
        let pfad = format!(r"C:\AC\wb-ca-{sitzung}.pem");
        s.legen(&[pfad]);
        let fehler = ca_kopie_anlegen(&s, AC, sitzung, AC_SID, CA_ZERTIFIKAT).expect_err(sitzung);
        assert!(ist_fehler_der_kopie(&fehler), "{sitzung}");
        assert!(
            !s.spur().iter().any(|z| z.starts_with("loeschen")),
            "{sitzung}"
        );
    }
}

/// The copy of a hard end in project X is no business of the start in project Y; the next start of the same number in X
/// replaces it, so the number is not locked (the decision of the way 2 of the copy of the CA).
#[test]
fn the_copy_of_project_x_stays_after_a_start_in_project_y_and_is_replaced_by_the_next_start_of_its_number_in_x()
 {
    let einstellungen = einst();
    let ordner_x = r"C:\AC\x";
    let ordner_y = r"C:\AC\y";
    let system = Ausgangsattrappe::mit(r#"{"bereit":true,"port":41002}"#);
    system.legen(&[ordner_x.to_owned(), ordner_y.to_owned()]);
    // a cloud session of project X makes its copy and ends hard: its helpers and its mark are gone, nothing is removed
    let g = ausgang_starten(&system, &ausgang(&einstellungen, "cloud-beispiel")).expect("7b in X");
    let kopie_x =
        ca_kopie_anlegen(&system, ordner_x, "s1", AC_SID, &g.ca_zertifikat).expect("copy in X");
    assert_eq!(kopie_x, format!(r"{ordner_x}\wb-ca-s1.pem"));
    drop(g);
    assert!(system.liegt().contains(ORDNER));
    // a start in project Y (another number) removes the folder of the exit of the ended session, never the copy in X
    let y_start = Ausgang {
        sitzung: "s2",
        ..ausgang(&einstellungen, "cloud-beispiel")
    };
    let g = ausgang_starten(&system, &y_start).expect("7b in Y");
    ca_kopie_anlegen(&system, ordner_y, "s2", AC_SID, &g.ca_zertifikat).expect("copy in Y");
    assert!(!system.liegt().contains(ORDNER));
    assert!(system.liegt().contains(&kopie_x));
    drop(g);
    // the next start of the number s1 in X replaces its copy
    let g = ausgang_starten(&system, &ausgang(&einstellungen, "cloud-beispiel"))
        .expect("7b in X again");
    let neu = ca_kopie_anlegen(&system, ordner_x, "s1", AC_SID, &g.ca_zertifikat)
        .expect("copy in X again");
    assert_eq!(neu, kopie_x);
    assert!(system.liegt().contains(&kopie_x));
    assert!(system.spur().contains(&format!("loeschen {kopie_x}")));
}

/// The throw-away CA of Windows (`winsys::ca`, the DER that CNG signs there) against the check of the exit under Linux
/// (`modellweg::ca::Ca::aus_inhalt`, the same check the exit runs under `x86_64-pc-windows-gnu`): the key pair and the signature
/// come from OpenSSL here, the encoding is the one of Windows. Condition 2 of the decision of the orchestrator, 11.12.2026.
#[cfg(target_os = "linux")]
mod ca_gegen_ausgang {
    use openssl::bn::BigNumContext;
    use openssl::ec::{EcGroup, EcKey, PointConversionForm};
    use openssl::ecdsa::EcdsaSig;
    use openssl::nid::Nid;
    use openssl::pkey::Private;
    use openssl::stack::Stack;
    use openssl::x509::X509StoreContext;
    use openssl::x509::store::X509StoreBuilder;

    /// Seconds since 1970 of now.
    fn jetzt() -> i64 {
        let s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_secs();
        i64::try_from(s).expect("seconds")
    }

    /// A CA of the Windows encoding for `teile`, with a key pair and a signature of OpenSSL.
    fn ca(teile: &winsys::ca::Teile<'_>) -> winsys::ca::WegwerfCa {
        let gruppe = EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).expect("curve");
        let paar: EcKey<Private> = EcKey::generate(&gruppe).expect("key");
        let mut ctx = BigNumContext::new().expect("context");
        let punkt: [u8; 65] = paar
            .public_key()
            .to_bytes(&gruppe, PointConversionForm::UNCOMPRESSED, &mut ctx)
            .expect("point")
            .try_into()
            .expect("65 bytes");
        let mut geheim: [u8; 32] = paar
            .private_key()
            .to_vec_padded(32)
            .expect("scalar")
            .try_into()
            .expect("32 bytes");
        let ca = winsys::ca::bauen(teile, &punkt, &geheim, |d| {
            let sig = EcdsaSig::sign(d, &paar).map_err(|_| winsys::Fehler::Form)?;
            let mut rs = [0u8; 64];
            rs[..32].copy_from_slice(
                &sig.r()
                    .to_vec_padded(32)
                    .map_err(|_| winsys::Fehler::Form)?,
            );
            rs[32..].copy_from_slice(
                &sig.s()
                    .to_vec_padded(32)
                    .map_err(|_| winsys::Fehler::Form)?,
            );
            Ok(rs)
        });
        geheim.fill(0);
        ca.unwrap_or_else(|_| panic!("the CA of the test"))
    }

    fn teile<'a>(hosts: &'a [&'a str], laufzeit: i64, grenzen: bool) -> winsys::ca::Teile<'a> {
        let nicht_vor = jetzt() - winsys::ca::VORLAUF;
        winsys::ca::Teile {
            hosts,
            sitzung: "s-1",
            nicht_vor,
            nicht_nach: nicht_vor + laufzeit,
            grenzen,
        }
    }

    /// The hosts of `ca_erlaubte_namen` of every case of `faelle/kopf-ziele.json` that has them.
    fn faelle() -> Vec<(String, Vec<String>)> {
        let pfad = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../spec/modellweg/faelle/kopf-ziele.json"
        );
        let text = std::fs::read_to_string(pfad).expect("cases");
        let wert: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        wert["faelle"]
            .as_array()
            .expect("cases")
            .iter()
            .filter_map(|f| {
                let namen = f["erwartet"]["ca_erlaubte_namen"].as_array()?;
                let namen: Vec<String> = namen
                    .iter()
                    .filter_map(|n| n.as_str().map(str::to_owned))
                    .collect();
                Some((f["name"].as_str().unwrap_or("?").to_owned(), namen))
            })
            .collect()
    }

    #[test]
    fn the_exit_takes_the_windows_ca_of_every_case_of_the_target_lists() {
        let faelle = faelle();
        assert_ne!(faelle.len(), 0);
        for (name, namen) in faelle {
            let hosts: Vec<&str> = namen.iter().map(String::as_str).collect();
            let c = ca(&teile(&hosts, winsys::ca::LAUFZEIT, true));
            assert!(
                modellweg::ca::Ca::aus_inhalt(&c.schluessel, &c.zertifikat, &hosts).is_some(),
                "{name}"
            );
        }
    }

    #[test]
    fn the_exit_refuses_a_ca_without_constraints_with_a_longer_lifetime_or_for_other_hosts() {
        let hosts = ["api.cloud.example", "telemetry.cloud.example"];
        // the counter part of each probe: the same CA in its right form is taken
        let gut = ca(&teile(&hosts, winsys::ca::LAUFZEIT, true));
        assert!(modellweg::ca::Ca::aus_inhalt(&gut.schluessel, &gut.zertifikat, &hosts).is_some());
        let ohne = ca(&teile(&hosts, winsys::ca::LAUFZEIT, false));
        assert!(
            modellweg::ca::Ca::aus_inhalt(&ohne.schluessel, &ohne.zertifikat, &hosts).is_none()
        );
        let lang = ca(&teile(&hosts, 25 * 3600, true));
        assert!(
            modellweg::ca::Ca::aus_inhalt(&lang.schluessel, &lang.zertifikat, &hosts).is_none()
        );
        let weniger = ca(&teile(&hosts[..1], winsys::ca::LAUFZEIT, true));
        assert!(
            modellweg::ca::Ca::aus_inhalt(&weniger.schluessel, &weniger.zertifikat, &hosts)
                .is_none()
        );
        // the key of another CA does not fit the certificate
        assert!(modellweg::ca::Ca::aus_inhalt(&ohne.schluessel, &gut.zertifikat, &hosts).is_none());
    }

    /// A leaf of the exit for a host of the list passes the check of a client that trusts the CA; one for a host outside the list
    /// fails at the name constraints.
    #[test]
    fn a_leaf_outside_the_list_fails_at_a_client_that_trusts_the_ca() {
        let hosts = ["api.cloud.example"];
        let c = ca(&teile(&hosts, winsys::ca::LAUFZEIT, true));
        let pruefer =
            modellweg::ca::Ca::aus_inhalt(&c.schluessel, &c.zertifikat, &hosts).expect("CA");
        let mut speicher = X509StoreBuilder::new().expect("store");
        speicher
            .add_cert(pruefer.zertifikat().clone())
            .expect("root");
        let speicher = speicher.build();
        let gilt = |host: &str| {
            let blatt = pruefer.blatt(host).expect("leaf");
            let kette = Stack::new().expect("chain");
            let mut ctx = X509StoreContext::new().expect("context");
            ctx.init(
                &speicher,
                &blatt.0,
                &kette,
                openssl::x509::X509StoreContextRef::verify_cert,
            )
            .expect("verify")
        };
        assert!(gilt("api.cloud.example"));
        assert!(!gilt("fremd.example"));
        assert!(!gilt("api.cloud.example.fremd.example"));
    }
}
