use super::*;
use crate::wb::probe::{HARNESS_DATEI, INSTALLATION};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// `halter.json` in the Linux form (the case `gute_konfig` of `halter::konfig`).
const HALTER_LINUX: &str = r#"{"fassung":1,"konten":{"1000":{"person":null}},"rollen":{"bruecke":"wb-bruecke"},"ziele":{"copilot":{"host":"api.example.invalid","port":443,"tls":true,"praefix":"","kopf":"authorization","vorsatz":"Bearer ","schluessel":"anmeldung.copilot","pfade":["GET /*","GET /copilot_internal/*","POST /chat/completions"]}},"server":{},"kids":{}}"#;

const PERSON: &str = "S-1-5-21-1-2-3-1001";

/// `lauf.json` in the Linux form (the case `GUT` of `lauf::konfig`).
const LAUF_LINUX: &str = r#"{"fassung":1,"einstellungen":"/srv/beispiel/e.json","vault":"/srv/beispiel/vault","protokoll":"/srv/beispiel/log","zustand":"/srv/beispiel/zustand","laufzeit":"/run/wb","sitzungen":"/srv/beispiel/s","gespraeche":"/srv/beispiel/zustand/gespraeche","heim":"/srv/beispiel/heim","path":"/usr/bin:/bin","programme":{"rangkern":"/usr/lib/werkbank/rangkern","modellweg":"/usr/lib/werkbank/werkbank-modellweg","kind":"/usr/lib/werkbank/werkbank-lauf-kind","such_mcp":"/usr/lib/werkbank/such-mcp","weiter":"/usr/lib/werkbank/einschluss-weiter"},"harness":{"pi":"/srv/beispiel/bin/pi","copilot":"/srv/beispiel/bin/copilot"},"programmordner":["/srv/beispiel/bin"],"schluessel":{"lokal":"/srv/beispiel/k/lokal"},"ca_zulassung":"offen"}"#;

/// `lauf.json` in the Windows form (paths below a drive letter, `lauf::konfig_form::lesen_text_windows`).
const LAUF_WINDOWS: &str = r#"{"fassung":1,"einstellungen":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\einstellungen.json","vault":"C:\\heim\\beispiel\\vault","protokoll":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\protokoll","zustand":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\zustand","laufzeit":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\laufzeit","sitzungen":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\sitzungen","gespraeche":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\gespraeche","heim":"C:\\heim\\beispiel","path":"C:\\Windows\\System32;C:\\Windows","programme":{"rangkern":"C:\\Programme\\Werkbank\\rangkern.exe","modellweg":"C:\\Programme\\Werkbank\\werkbank-modellweg.exe","kind":"C:\\Programme\\Werkbank\\werkbank-lauf-kind.exe","such_mcp":"C:\\Programme\\Werkbank\\such-mcp.exe","weiter":"C:\\Programme\\Werkbank\\einschluss-weiter.exe"},"harness":{"pi":"C:\\Programme\\Werkbank\\pi\\cli.js","copilot":"C:\\Programme\\Werkbank\\copilot.exe"},"programmordner":["C:\\Programme\\Werkbank"],"schluessel":{"lokal":"C:\\heim\\beispiel\\AppData\\Local\\agent-workbench\\k\\lokal"},"ca_zulassung":"offen"}"#;

/// The verdict on `datei` in the lines of `e`: the line whose file name in brackets is `datei`.
fn zeile_von(e: &Ergebnis, datei: &str) -> String {
    e.zeilen
        .iter()
        .find(|z| z.contains(&format!("({datei})")) || z.contains(&format!("({datei},")))
        .cloned()
        .unwrap_or_default()
}

/// The profile of the first start, the source of `vorgabe.json` (package, `postinst` step 2d).
fn erststart() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../spec/einstellungen/erststart.json"),
    )
    .expect("erststart.json")
}

fn einschluss() -> Vec<u8> {
    laufdateien::einschluss_json(
        &["C:\\Projekte\\a".to_owned()],
        &laufdateien::programmordner(INSTALLATION),
    )
    .expect("einschluss.json")
}

/// A machine for the tests: every answer is set by the test, every reading is written down.
struct Attrappe {
    plattform: Plattform,
    person: Result<Sid, Ende>,
    installation: Result<String, Ende>,
    dateien: BTreeMap<&'static str, Lesung>,
    firma: Result<Option<Value>, Befund>,
    gelesen: RefCell<Vec<String>>,
    gemeldet: RefCell<Vec<String>>,
    /// `erhoeht` of `setzen harness` answers "not elevated" instead of failing.
    nicht_erhoeht: bool,
}

impl Attrappe {
    fn windows() -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert("harness", Lesung::Bytes(HARNESS_DATEI.as_bytes().to_vec()));
        dateien.insert("halter", Lesung::Fehlt);
        dateien.insert("lauf", Lesung::Bytes(LAUF_WINDOWS.as_bytes().to_vec()));
        dateien.insert("vorgabe", Lesung::Bytes(erststart()));
        dateien.insert("einschluss", Lesung::Bytes(einschluss()));
        Self {
            plattform: Plattform::Windows,
            person: Ok(Sid::aus_text(PERSON).expect("sid")),
            installation: Ok(INSTALLATION.to_owned()),
            dateien,
            firma: Ok(None),
            gelesen: RefCell::new(Vec::new()),
            gemeldet: RefCell::new(Vec::new()),
            nicht_erhoeht: false,
        }
    }

    fn linux() -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert("halter", Lesung::Bytes(HALTER_LINUX.as_bytes().to_vec()));
        dateien.insert("lauf", Lesung::Bytes(LAUF_LINUX.as_bytes().to_vec()));
        dateien.insert("vorgabe", Lesung::Bytes(erststart()));
        Self {
            plattform: Plattform::Linux,
            person: Err(Ende::Aufruf),
            installation: Err(Ende::OrtFremd),
            dateien,
            firma: Ok(Some(
                serde_json::json!({"admins": ["admin-beispiel"], "werte": {"effort.grenzen": []}}),
            )),
            gelesen: RefCell::new(Vec::new()),
            gemeldet: RefCell::new(Vec::new()),
            nicht_erhoeht: false,
        }
    }
}

impl Quelle for Attrappe {
    fn plattform(&self) -> Plattform {
        self.plattform
    }
    fn person(&self, _konto: &str) -> Result<Sid, Ende> {
        self.person.clone()
    }
    fn installation(&self) -> Result<String, Ende> {
        self.installation.clone()
    }
    fn lesen(&self, datei: Datei, person: Option<&Sid>) -> Lesung {
        self.gelesen.borrow_mut().push(format!(
            "{} {}",
            datei.name(),
            person.map_or_else(|| "-".to_owned(), Sid::text)
        ));
        self.dateien
            .get(datei.name())
            .cloned()
            .unwrap_or(Lesung::Fehlt)
    }
    fn firmenvorgabe(&self) -> Result<Option<Value>, Befund> {
        self.firma.clone()
    }
    fn ablehnung_melden(&self, zeile: &str) {
        self.gemeldet.borrow_mut().push(zeile.to_owned());
    }
}

/// `wb vorgabe setzen` of this machine: every call fails, so a test sees when it is reached.
impl setzen::Schreiber for Attrappe {
    fn erhoeht(&self) -> Result<bool, Ende> {
        self.gelesen.borrow_mut().push("erhoeht".to_owned());
        if self.nicht_erhoeht {
            return Ok(false);
        }
        Err(Ende::System)
    }
    fn installation(&self) -> Result<String, Ende> {
        Err(Ende::System)
    }
    fn harness_pfad(&self) -> Result<String, Ende> {
        Err(Ende::System)
    }
    fn harness_lesen(&self, _pfad: &str) -> Result<Option<Vec<u8>>, Ende> {
        Err(Ende::System)
    }
    fn neu_anlegen(&self, _pfad: &str, _bytes: &[u8]) -> Result<(), setzen::Fehler> {
        Err(setzen::Fehler::Ende(Ende::System))
    }
    fn ersetzen(&self, _von: &str, _nach: &str) -> Result<(), Ende> {
        Err(Ende::System)
    }
}

/// `wb vorgabe setzen route-lokal` of this machine: every call fails, so a test sees when it is reached.
impl setzen::route::Schreiber for Attrappe {
    fn ist_erhoeht(&self) -> Result<bool, Ende> {
        self.gelesen.borrow_mut().push("route erhoeht".to_owned());
        Err(Ende::System)
    }
    fn person_sid(&self, _konto: &str) -> Result<Sid, Ende> {
        Err(Ende::System)
    }
    fn vorgabe_pfad(&self, _person: &Sid) -> Result<String, Ende> {
        Err(Ende::System)
    }
    fn genau_lesen(&self, _pfad: &str, _person: &Sid) -> Result<Vec<u8>, setzen::route::Fehler> {
        Err(setzen::route::Fehler::Ende(Ende::System))
    }
    fn genau_ersetzen(
        &self,
        _pfad: &str,
        _person: &Sid,
        _alt: &[u8],
        _neu: &[u8],
    ) -> Result<(), setzen::route::Fehler> {
        Err(setzen::route::Fehler::Ende(Ende::System))
    }
    fn wie_lauf_lesen(&self, _pfad: &str, _person: &Sid) -> Result<Vec<u8>, setzen::route::Fehler> {
        Err(setzen::route::Fehler::Ende(Ende::System))
    }
}

/// `wb vorgabe setzen zielrepo` of this machine: every call fails, so a test sees when it is reached.
impl setzen::zielrepo::Schreiber for Attrappe {
    fn als_root(&self) -> Result<bool, Ende> {
        self.gelesen.borrow_mut().push("zielrepo root".to_owned());
        Err(Ende::System)
    }
    fn uid_von(&self, _konto: &str) -> Result<u32, Ende> {
        Err(Ende::System)
    }
    fn hook_lesen(&self, _pfad: &str) -> Result<Vec<u8>, setzen::zielrepo::Fehler> {
        Err(setzen::zielrepo::Fehler::Ende(Ende::System))
    }
    fn optionen_lesen(&self, _pfad: &str) -> Result<Vec<u8>, setzen::zielrepo::Fehler> {
        Err(setzen::zielrepo::Fehler::Ende(Ende::System))
    }
    fn optionen_tauschen(
        &self,
        _pfad: &str,
        _alt: &[u8],
        _neu: &[u8],
    ) -> Result<(), setzen::zielrepo::Fehler> {
        Err(setzen::zielrepo::Fehler::Ende(Ende::System))
    }
    fn wie_hook_lesen(&self, _pfad: &str) -> Result<Vec<u8>, setzen::zielrepo::Fehler> {
        Err(setzen::zielrepo::Fehler::Ende(Ende::System))
    }
}

#[test]
fn setzen_zielrepo_runs_only_under_linux_and_goes_to_its_command() {
    let aufruf = [
        "setzen",
        "zielrepo",
        "anna",
        "https://git.firma.example/team/produkt.git",
    ];
    let w = Attrappe::windows();
    assert_eq!(rufe(&aufruf, &w).rc, 64);
    assert!(w.gelesen.borrow().is_empty());
    let l = Attrappe::linux();
    assert_eq!(rufe(&aufruf, &l).rc, 70);
    assert_eq!(*l.gelesen.borrow(), vec!["zielrepo root"]);
    // a wrong form and a URL the gate refuses never reach the machine
    for a in [
        &["setzen", "zielrepo", "anna"][..],
        &["setzen", "zielrepo", "anna", "/srv/git/produkt"],
    ] {
        let l = Attrappe::linux();
        assert!(matches!(rufe(a, &l).rc, 64 | 65), "{a:?}");
        assert!(l.gelesen.borrow().is_empty(), "{a:?}");
    }
}

#[test]
fn setzen_repo_projekt_runs_only_under_linux_and_goes_to_its_command() {
    let aufruf = [
        "setzen",
        "repo-projekt",
        "anna",
        "https://git.firma.example/team/produkt.git",
        "produkt",
    ];
    let w = Attrappe::windows();
    assert_eq!(rufe(&aufruf, &w).rc, 64);
    assert!(w.gelesen.borrow().is_empty());
    // the same machine as `setzen zielrepo`: the first step is the check of the elevation
    let l = Attrappe::linux();
    assert_eq!(rufe(&aufruf, &l).rc, 70);
    assert_eq!(*l.gelesen.borrow(), vec!["zielrepo root"]);
    // a wrong form, a URL and a project the gate refuses never reach the machine
    for a in [
        &[
            "setzen",
            "repo-projekt",
            "anna",
            "https://git.firma.example/team/produkt",
        ][..],
        &[
            "setzen",
            "repo-projekt",
            "anna",
            "/srv/git/produkt",
            "produkt",
        ],
        &[
            "setzen",
            "repo-projekt",
            "anna",
            "https://git.firma.example/team/produkt",
            "Produkt",
        ],
    ] {
        let l = Attrappe::linux();
        assert!(matches!(rufe(a, &l).rc, 64 | 65), "{a:?}");
        assert!(l.gelesen.borrow().is_empty(), "{a:?}");
    }
}

#[test]
fn setzen_route_lokal_runs_only_under_windows_and_goes_to_its_command() {
    let aufruf = [
        "setzen",
        "route-lokal",
        "anna",
        "--ziel",
        "http://127.0.0.1:11434/v1",
        "--modell",
        "qwen3:8b",
    ];
    let l = Attrappe::linux();
    assert_eq!(rufe(&aufruf, &l).rc, 64);
    assert!(l.gelesen.borrow().is_empty());
    let w = Attrappe::windows();
    assert_eq!(rufe(&aufruf, &w).rc, 70);
    assert_eq!(*w.gelesen.borrow(), vec!["route erhoeht"]);
    // a wrong form never reaches the machine
    let w = Attrappe::windows();
    assert_eq!(rufe(&["setzen", "route-lokal", "anna"], &w).rc, 64);
    assert!(w.gelesen.borrow().is_empty());
}

#[test]
fn setzen_schluessel_runs_only_under_windows_and_goes_to_its_command() {
    let aufruf = [
        "setzen",
        "schluessel",
        "anna",
        "lokal",
        "C:\\Users\\anna\\schluessel-lokal.txt",
    ];
    let l = Attrappe::linux();
    assert_eq!(rufe(&aufruf, &l).rc, 64);
    assert!(l.gelesen.borrow().is_empty());
    let w = Attrappe::windows();
    assert_eq!(rufe(&aufruf, &w).rc, 70);
    assert_eq!(*w.gelesen.borrow(), vec!["route erhoeht"]);
    // a wrong form, a path without form and a route without form never reach the machine
    for a in [
        &["setzen", "schluessel", "anna", "lokal"][..],
        &["setzen", "schluessel", "anna", "lokal", "schluessel.txt"],
        &["setzen", "schluessel", "anna", "Lokal", "C:\\k\\s.txt"],
    ] {
        let w = Attrappe::windows();
        assert!(matches!(rufe(a, &w).rc, 64 | 65), "{a:?}");
        assert!(w.gelesen.borrow().is_empty(), "{a:?}");
    }
}

#[test]
fn setzen_runs_only_under_windows() {
    let l = Attrappe::linux();
    assert_eq!(
        rufe(&["setzen", "harness", "pi", "C:\\x\\pi.exe"], &l).rc,
        64
    );
    assert!(l.gelesen.borrow().is_empty());
    let w = Attrappe::windows();
    assert_eq!(
        rufe(&["setzen", "harness", "pi", "C:\\x\\pi.exe"], &w).rc,
        70
    );
    assert_eq!(*w.gelesen.borrow(), vec!["erhoeht"]);
}

fn rufe(a: &[&str], q: &Attrappe) -> Ergebnis {
    ausfuehren(a, q)
}

fn codes(e: &Ergebnis) -> Vec<String> {
    e.zeilen
        .iter()
        .map(|z| z.split(':').next().unwrap_or_default().to_owned())
        .collect()
}

// ---- the call ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_wrong_call_ends_with_64() {
    let w = Attrappe::windows();
    for a in [
        &[][..],
        &["x"],
        &["pruefen", "a", "b"],
        &["setzen"],
        &["zeigen", "a", "b"],
    ] {
        let e = rufe(a, &w);
        assert_eq!(e.rc, 64, "{a:?}");
        assert_eq!(e.strom, Strom::Stderr);
        assert_eq!(e.zeilen, vec![Ende::Aufruf.zeile()]);
    }
    // under Linux the files are of the machine: no account
    let l = Attrappe::linux();
    assert_eq!(rufe(&["pruefen", "admin-beispiel"], &l).rc, 64);
    assert!(l.gelesen.borrow().is_empty(), "nothing is read");
}

// ---- pruefen -----------------------------------------------------------------------------------------------------------------

#[test]
fn windows_without_account_reads_only_the_files_of_the_machine() {
    let w = Attrappe::windows();
    let e = rufe(&["pruefen"], &w);
    assert_eq!(e.strom, Strom::Stdout);
    assert_eq!(
        e.zeilen,
        vec![
            "wb.vorgabe_fehlt_erlaubt: Die Datei fehlt; sie ist nicht noetig (firmenvorgabe).",
            "wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (harness).",
            "wb.vorgabe_fehlt: Die Datei fehlt; sie ist noetig (halter).",
            "wb.vorgabe_rot: 1 Befunde.",
        ]
    );
    assert_eq!(e.rc, 1);
    assert_eq!(*w.gelesen.borrow(), vec!["harness -", "halter -"]);
}

#[test]
fn windows_with_account_reads_the_files_of_the_person_with_its_sid() {
    let mut w = Attrappe::windows();
    w.dateien.insert("halter", Lesung::Unsicher);
    let e = rufe(&["pruefen", "beispiel"], &w);
    assert_eq!(
        codes(&e),
        vec![
            "wb.vorgabe_fehlt_erlaubt",
            "wb.vorgabe_gut",
            "wb.vorgabe_unsicher",
            "wb.vorgabe_gut",
            "wb.vorgabe_gut",
            "wb.vorgabe_gut",
            "wb.vorgabe_rot",
        ]
    );
    assert_eq!(
        e.zeilen.last().map(String::as_str),
        Some("wb.vorgabe_rot: 1 Befunde.")
    );
    assert_eq!(e.rc, 1);
    // lauf.json is read with the sid of the person, like the other files of the person
    assert_eq!(
        *w.gelesen.borrow(),
        vec![
            "harness -".to_owned(),
            "halter -".to_owned(),
            format!("lauf {PERSON}"),
            format!("vorgabe {PERSON}"),
            format!("einschluss {PERSON}"),
        ]
    );
}

#[test]
fn an_account_that_is_no_person_is_one_finding_and_no_file_of_a_person_is_read() {
    let mut w = Attrappe::windows();
    w.person = Err(Ende::KeinePerson);
    let e = rufe(&["pruefen", "S-1-5-18"], &w);
    assert_eq!(
        codes(&e),
        vec![
            "wb.vorgabe_fehlt_erlaubt",
            "wb.vorgabe_gut",
            "wb.vorgabe_fehlt",
            "wb.vorgabe_konto",
            "wb.vorgabe_rot",
        ]
    );
    assert_eq!(
        e.zeilen.last().map(String::as_str),
        Some("wb.vorgabe_rot: 2 Befunde.")
    );
    assert_eq!(*w.gelesen.borrow(), vec!["harness -", "halter -"]);
}

#[test]
fn every_form_is_judged_by_the_reader_of_the_product() {
    let mut w = Attrappe::windows();
    w.dateien
        .insert("harness", Lesung::Bytes(b"{\"fassung\":1}".to_vec()));
    w.dateien.insert("vorgabe", Lesung::Bytes(b"{".to_vec()));
    w.dateien
        .insert("einschluss", Lesung::Bytes(b"[]".to_vec()));
    w.dateien
        .insert("halter", Lesung::Bytes(HALTER_LINUX.as_bytes().to_vec()));
    w.dateien.insert("lauf", Lesung::Bytes(b"{".to_vec()));
    w.firma = Err(firmenvorgabe_befund("firmenvorgabe.ladefehler"));
    let e = rufe(&["pruefen", "beispiel"], &w);
    assert_eq!(
        e.zeilen,
        vec![
            "wb.vorgabe_form: Die Datei hat eine falsche Form (firmenvorgabe, firmenvorgabe.ladefehler).".to_owned(),
            "wb.vorgabe_form: Die Datei hat eine falsche Form (harness).".to_owned(),
            // the Linux form of halter.json is no Windows form
            "wb.vorgabe_form: Die Datei hat eine falsche Form (halter).".to_owned(),
            "wb.vorgabe_form: Die Datei hat eine falsche Form (lauf, lauf.konfig_kaputt).".to_owned(),
            format!(
                "wb.vorgabe_form: Die Datei hat eine falsche Form (vorgabe, {}).",
                einstellungen::lesen(b"{").map(|_| ()).expect_err("broken").code()
            ),
            "wb.vorgabe_form: Die Datei hat eine falsche Form (einschluss, einschluss.json_ungueltig).".to_owned(),
            "wb.vorgabe_rot: 6 Befunde.".to_owned(),
        ]
    );
}

#[test]
fn readings_without_bytes_give_their_codes() {
    let mut w = Attrappe::windows();
    w.dateien.insert("harness", Lesung::System);
    w.firma = Err(firmenvorgabe_befund(FIRMENVORGABE_UNSICHER));
    let e = rufe(&["pruefen"], &w);
    assert_eq!(
        codes(&e),
        vec![
            "wb.vorgabe_unsicher",
            "wb.vorgabe_system",
            "wb.vorgabe_fehlt",
            "wb.vorgabe_rot"
        ]
    );
    // the folder of the installation cannot be named: the harness file cannot be judged
    let mut w = Attrappe::windows();
    w.installation = Err(Ende::OrtFremd);
    assert_eq!(codes(&rufe(&["pruefen"], &w))[1], "wb.vorgabe_system");
}

#[test]
fn linux_reads_the_files_of_the_machine_and_names_the_missing_readers() {
    let l = Attrappe::linux();
    let e = rufe(&["pruefen"], &l);
    assert_eq!(
        codes(&e),
        vec![
            "wb.vorgabe_gut",
            "wb.vorgabe_gut",
            "wb.vorgabe_leser_fehlt",
            "wb.vorgabe_gut",
            "wb.vorgabe_gut",
            "wb.vorgabe_rot",
        ]
    );
    assert_eq!(
        e.zeilen[2],
        "wb.vorgabe_leser_fehlt: Der Leser des Produkts ist in wb noch nicht eingebunden (anker)."
    );
    assert_eq!(e.rc, 1);
    assert_eq!(*l.gelesen.borrow(), vec!["halter -", "lauf -", "vorgabe -"]);
}

#[test]
fn green_has_rc_0() {
    let stand = Stand {
        dateien: vec![
            (Datei::Harness, Befund::Gut, Vec::new()),
            (Datei::Firmenvorgabe, Befund::FehltErlaubt, Vec::new()),
        ],
        konto_gut: Some(true),
    };
    let e = pruefen(&stand);
    assert_eq!(e.rc, 0);
    assert_eq!(e.zeilen.last().map(String::as_str), Some(GRUEN));
}

#[test]
fn every_line_is_ascii_without_path_sid_or_name_and_short() {
    let befunde = [
        Befund::Gut,
        Befund::FehltErlaubt,
        Befund::Fehlt,
        Befund::Unsicher,
        Befund::Form(None),
        Befund::Form(Some("einschluss.schluessel_unbekannt")),
        Befund::LeserFehlt,
        Befund::System,
    ];
    for d in [
        Datei::Firmenvorgabe,
        Datei::Harness,
        Datei::Halter,
        Datei::Anker,
        Datei::Lauf,
        Datei::Vorgabe,
        Datei::Einschluss,
    ] {
        for b in befunde {
            let z = b.zeile(d);
            assert!(z.is_ascii() && z.len() <= 200, "{z}");
            assert!(
                !z.contains('\\') && !z.contains('/') && !z.contains("S-1-"),
                "{z}"
            );
            assert!(z.starts_with(&format!("{}: ", b.code())), "{z}");
            assert_eq!(b.rot(), !matches!(b, Befund::Gut | Befund::FehltErlaubt));
        }
    }
    for z in [KONTO, GRUEN] {
        assert!(z.is_ascii() && z.len() <= 200);
    }
}

#[test]
fn the_lists_of_both_systems() {
    let w: Vec<_> = dateien(Plattform::Windows)
        .iter()
        .map(|e| (e.datei.name(), e.noetig, e.person))
        .collect();
    assert_eq!(
        w,
        vec![
            ("firmenvorgabe", false, false),
            ("harness", true, false),
            ("halter", true, false),
            ("lauf", true, true),
            ("vorgabe", true, true),
            ("einschluss", true, true),
        ]
    );
    let l: Vec<_> = dateien(Plattform::Linux)
        .iter()
        .map(|e| (e.datei.name(), e.noetig, e.person))
        .collect();
    assert_eq!(
        l,
        vec![
            ("firmenvorgabe", false, false),
            ("halter", true, false),
            ("anker", false, false),
            ("lauf", true, false),
            ("vorgabe", true, false),
        ]
    );
}

// ---- zeigen ------------------------------------------------------------------------------------------------------------------

#[test]
fn zeigen_prints_the_values_in_a_fixed_order_and_hides_secrets_and_accounts() {
    let l = Attrappe::linux();
    let e = rufe(&["zeigen"], &l);
    assert_eq!(e.strom, Strom::Stdout);
    assert_eq!(e.rc, 1, "the reader of anker is missing");
    let z = &e.zeilen;
    assert!(
        z.contains(&"firmenvorgabe.admins = (verborgen)".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"firmenvorgabe.werte.effort.grenzen = []".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"halter.konten = (verborgen)".to_owned()),
        "{z:?}"
    );
    assert!(z.contains(&"halter.kids = (verborgen)".to_owned()), "{z:?}");
    assert!(
        z.contains(&"halter.ziele.copilot.schluessel = (verborgen)".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"halter.ziele.copilot.port = 443".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"anker = wb.vorgabe_leser_fehlt".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"lauf.programme.rangkern = /usr/lib/werkbank/rangkern".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"lauf.schluessel = (verborgen)".to_owned()),
        "{z:?}"
    );
    assert!(
        !z.iter().any(|x| x.contains("/srv/beispiel/k/lokal")),
        "{z:?}"
    );
    assert!(z.iter().any(|x| x.starts_with("vorgabe.")), "{z:?}");
    assert!(
        !z.iter()
            .any(|x| x.contains("admin-beispiel") || x.contains("anmeldung.copilot")),
        "{z:?}"
    );
    // fixed order: the files in the order of the list
    let erste: Vec<&str> = z
        .iter()
        .map(|x| x.split(['.', ' ']).next().unwrap_or_default())
        .collect();
    let mut sortiert = erste.clone();
    sortiert.dedup();
    assert_eq!(
        sortiert,
        vec!["firmenvorgabe", "halter", "anker", "lauf", "vorgabe"]
    );
    // the same machine gives the same lines
    assert_eq!(rufe(&["zeigen"], &l).zeilen, e.zeilen);
    for x in z {
        assert!(x.is_ascii(), "{x}");
    }
}

#[test]
fn zeigen_under_windows_prints_harness_and_enclosure() {
    let w = Attrappe::windows();
    let e = rufe(&["zeigen", "beispiel"], &w);
    let z = &e.zeilen;
    assert!(z.contains(&"harness.fassung = 1".to_owned()), "{z:?}");
    assert!(
        z.contains(
            &"harness.programmordner = C:\\Program Files\\nodejs\\node_modules\\@github\\copilot"
                .to_owned()
        ),
        "{z:?}"
    );
    assert!(
        z.contains(&"einschluss.projektwurzeln = C:\\Projekte\\a".to_owned()),
        "{z:?}"
    );
    assert!(
        z.contains(&"einschluss.shell = powershell".to_owned()),
        "{z:?}"
    );
    assert!(z.contains(&"halter = wb.vorgabe_fehlt".to_owned()), "{z:?}");
    assert!(
        z.contains(&"firmenvorgabe = wb.vorgabe_fehlt_erlaubt".to_owned()),
        "{z:?}"
    );
    assert_eq!(e.rc, 1);
    let mut w = Attrappe::windows();
    w.person = Err(Ende::KontoUnbekannt);
    let e = rufe(&["zeigen", "x"], &w);
    assert_eq!(e.zeilen.last().map(String::as_str), Some(KONTO));
}

#[test]
fn ascii_escapes_every_other_character() {
    assert_eq!(ascii("C:\\Users\\J\u{f6}rg"), "C:\\Users\\J\\u{f6}rg");
    assert_eq!(ascii("a\nb\u{7f}"), "a\\u{a}b\\u{7f}");
    assert_eq!(ascii(" ~"), " ~");
}

#[test]
fn hidden_keys() {
    for k in [
        "schluessel",
        "Token",
        "eingeschraenktes_token",
        "kids",
        "admins",
        "konten",
        "geheim",
        "passwort",
        "client_secret",
    ] {
        assert!(verborgen(k), "{k}");
    }
    for k in ["port", "host", "fassung", "werte", "ziele"] {
        assert!(!verborgen(k), "{k}");
    }
    let mut w = Vec::new();
    flach(
        "",
        &serde_json::json!({"a": [1, {"b": null}], "c": {}, "token": "x"}),
        &mut w,
    );
    assert_eq!(
        w,
        vec![
            ("a[0]".to_owned(), "1".to_owned()),
            ("a[1].b".to_owned(), "null".to_owned()),
            ("c".to_owned(), "{}".to_owned()),
            ("token".to_owned(), VERBORGEN_WERT.to_owned()),
        ]
    );
}

// ---- the readings of the real machine ----------------------------------------------------------------------------------------

#[test]
fn the_errors_of_the_opening() {
    assert_eq!(oeffnen_fehler(winsys::Fehler::Fehlt), Lesung::Fehlt);
    for f in [
        winsys::Fehler::Umgelenkt,
        winsys::Fehler::Art,
        winsys::Fehler::Fremd,
        winsys::Fehler::Offen,
        winsys::Fehler::Volume,
    ] {
        assert_eq!(oeffnen_fehler(f), Lesung::Unsicher, "{f:?}");
    }
    assert_eq!(oeffnen_fehler(winsys::Fehler::System), Lesung::System);
    assert_eq!(harness_lesung(Ende::HarnessFehlt), Lesung::Fehlt);
    assert_eq!(harness_lesung(Ende::HarnessUnsicher), Lesung::Unsicher);
    assert_eq!(harness_lesung(Ende::OrtFremd), Lesung::Unsicher);
    assert_eq!(harness_lesung(Ende::System), Lesung::System);
    assert_eq!(
        firmenvorgabe_befund(FIRMENVORGABE_UNSICHER),
        Befund::Unsicher
    );
    assert_eq!(
        firmenvorgabe_befund("firmenvorgabe.ladefehler"),
        Befund::Form(Some("firmenvorgabe.ladefehler"))
    );
}

#[test]
fn the_rule_of_a_file_under_linux() {
    assert!(unix_gut(false, true, false, 0, 0o100_644));
    assert!(unix_gut(true, false, true, 0, 0o040_755));
    assert!(
        !unix_gut(false, true, false, 1000, 0o100_644),
        "another owner"
    );
    assert!(!unix_gut(false, true, false, 0, 0o100_664), "group writes");
    assert!(!unix_gut(false, true, false, 0, 0o100_646), "others write");
    assert!(
        !unix_gut(true, false, false, 0, 0o040_755),
        "a folder is no file"
    );
    assert!(
        !unix_gut(false, false, false, 0, 0o120_777),
        "a link is no file"
    );
    assert!(
        !unix_gut(false, true, true, 0, 0o100_644),
        "a file is no folder"
    );
}

/// The real machine under Linux reads the files of `/etc/werkbank` only; its list and its codes stay fixed whatever the machine
/// holds.
#[cfg(unix)]
#[test]
fn the_real_machine_outside_windows() {
    let e = rufe_echt(&["pruefen"]);
    assert_eq!(e.zeilen.len(), 6, "{:?}", e.zeilen);
    assert!(e.zeilen[2].starts_with("wb.vorgabe_leser_fehlt: "));
    assert!(
        !e.zeilen[3].contains("wb.vorgabe_leser_fehlt"),
        "{:?}",
        e.zeilen
    );
    assert_eq!(e.rc, 1);
    assert_eq!(Quelle::plattform(&Echt), Plattform::Linux);
    assert_eq!(Quelle::lesen(&Echt, Datei::Harness, None), Lesung::System);
}

#[cfg(unix)]
fn rufe_echt(a: &[&str]) -> Ergebnis {
    ausfuehren(a, &Echt)
}

// ---- lauf.json -----------------------------------------------------------------------------------------------------------

#[test]
fn lauf_is_judged_by_the_reader_of_lauf_under_windows() {
    let mut w = Attrappe::windows();
    let gut = rufe(&["pruefen", "beispiel"], &w);
    assert_eq!(
        zeile_von(&gut, "lauf"),
        "wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (lauf).",
    );
    // the Linux form is no Windows form: the reader of "Lauf starten" gives no code, so the code is its `lauf.konfig_kaputt`
    w.dateien
        .insert("lauf", Lesung::Bytes(LAUF_LINUX.as_bytes().to_vec()));
    assert_eq!(
        zeile_von(&rufe(&["pruefen", "beispiel"], &w), "lauf"),
        "wb.vorgabe_form: Die Datei hat eine falsche Form (lauf, lauf.konfig_kaputt).",
    );
    w.dateien.insert("lauf", Lesung::Fehlt);
    assert_eq!(
        zeile_von(&rufe(&["pruefen", "beispiel"], &w), "lauf"),
        "wb.vorgabe_fehlt: Die Datei fehlt; sie ist noetig (lauf).",
    );
    w.dateien.insert("lauf", Lesung::Unsicher);
    assert_eq!(
        zeile_von(&rufe(&["pruefen", "beispiel"], &w), "lauf"),
        "wb.vorgabe_unsicher: Die Datei ist umgelenkt oder nicht in der Hand der Administratoren (lauf).",
    );
    w.dateien
        .insert("lauf", Lesung::Bytes(LAUF_WINDOWS.as_bytes().to_vec()));
    let e = rufe(&["zeigen", "beispiel"], &w);
    assert!(
        e.zeilen.contains(
            &"lauf.programme.rangkern = C:\\Programme\\Werkbank\\rangkern.exe".to_owned()
        ),
        "{:?}",
        e.zeilen
    );
    assert!(
        e.zeilen
            .contains(&"lauf.schluessel = (verborgen)".to_owned()),
        "{:?}",
        e.zeilen
    );
}

#[test]
fn lauf_is_judged_by_the_reader_of_lauf_under_linux() {
    let mut l = Attrappe::linux();
    assert_eq!(
        zeile_von(&rufe(&["pruefen"], &l), "lauf"),
        "wb.vorgabe_gut: Die Datei hat die Form ihres Vertrags (lauf).",
    );
    l.dateien
        .insert("lauf", Lesung::Bytes(LAUF_WINDOWS.as_bytes().to_vec()));
    assert_eq!(
        zeile_von(&rufe(&["pruefen"], &l), "lauf"),
        "wb.vorgabe_form: Die Datei hat eine falsche Form (lauf, lauf.konfig_kaputt).",
    );
    l.dateien.insert("lauf", Lesung::Fehlt);
    assert_eq!(
        zeile_von(&rufe(&["pruefen"], &l), "lauf"),
        "wb.vorgabe_fehlt: Die Datei fehlt; sie ist noetig (lauf).",
    );
    l.dateien.insert("lauf", Lesung::System);
    assert_eq!(
        zeile_von(&rufe(&["pruefen"], &l), "lauf"),
        "wb.vorgabe_system: Ein Aufruf des Systems scheiterte (lauf).",
    );
}

// ---- zeigen --alle -----------------------------------------------------------------------------------------------------------

#[test]
fn zeigen_alle_lists_every_key_of_the_catalogue_on_both_systems() {
    let l = Attrappe::linux();
    let e = rufe(&["zeigen", "--alle"], &l);
    assert_eq!(e.rc, 0);
    assert_eq!(e.strom, Strom::Stdout);
    assert_eq!(e.zeilen.len(), regelebenen::katalog::KATALOG.len() + 1);
    assert!(
        e.zeilen.iter().any(|z| z
            == "effort.grenzen vorgabe=[] firma=[] wirksam=[] herkunft=firma dienst=wb.dienst_nicht_erreichbar"),
        "{:?}",
        e.zeilen
    );
    assert!(
        l.gelesen.borrow().is_empty(),
        "only the company default is read"
    );
    let w = Attrappe::windows();
    let e = rufe(&["zeigen", "--alle"], &w);
    assert_eq!(e.rc, 0);
    assert!(e.zeilen.iter().any(|z| z
        == "protokoll.aufbewahrung_tage vorgabe=365 firma=- wirksam=365 herkunft=vorgabe dienst=wb.dienst_nicht_erreichbar"));
    // `--alle` takes no account and nothing else
    for a in [&["zeigen", "--alle", "x"][..], &["zeigen", "x", "--alle"]] {
        assert_eq!(rufe(a, &l).rc, 64, "{a:?}");
    }
}

// ---- refusals of setzen in the log of the machine (A135) -------------------------------------------------------------------------

#[test]
fn a_refusal_for_missing_rights_is_reported_once_with_the_subcommand() {
    let mut w = Attrappe::windows();
    w.nicht_erhoeht = true;
    let e = rufe(&["setzen", "harness", "pi", "C:\\x\\pi.exe"], &w);
    assert_eq!(e.rc, 77);
    assert_eq!(codes(&e), ["wb.nicht_erhoeht"]);
    assert_eq!(
        *w.gemeldet.borrow(),
        vec!["wb vorgabe setzen harness abgelehnt: wb.nicht_erhoeht".to_owned()]
    );
}

#[test]
fn a_wrong_call_and_a_failure_of_the_system_write_nothing() {
    // Aufruffehler schreibt nichts: rc 64 on both systems, also with a word the program does not know
    let l = Attrappe::linux();
    assert_eq!(rufe(&["setzen", "harness", "pi", "x"], &l).rc, 64);
    let w = Attrappe::windows();
    assert_eq!(rufe(&["setzen", "geheim-pfad"], &w).rc, 64);
    assert_eq!(rufe(&["setzen", "zielrepo", "a", "b"], &w).rc, 64);
    // a failure of the system (70) is no refusal for a missing authority
    assert_eq!(
        rufe(&["setzen", "harness", "pi", "C:\\x\\pi.exe"], &w).rc,
        70
    );
    // reading writes nothing
    for a in [&["pruefen"][..], &["zeigen"], &["zeigen", "--alle"], &["x"]] {
        let _ = rufe(a, &l);
    }
    assert!(l.gemeldet.borrow().is_empty());
    assert!(w.gemeldet.borrow().is_empty());
}

#[test]
fn the_line_takes_only_a_code_of_authority_and_the_account_as_a_number() {
    let rot = |rc: u8, zeile: &str| Ergebnis {
        rc,
        strom: Strom::Stderr,
        zeilen: vec![zeile.to_owned()],
    };
    for code in BEFUGNIS_CODES {
        assert_eq!(
            ablehnung_zeile(
                &["setzen", "zielrepo", "u"],
                &rot(1, &format!("{code}: Satz."))
            ),
            Some(format!("wb vorgabe setzen zielrepo abgelehnt: {code}"))
        );
    }
    assert_eq!(
        ablehnung_zeile(&["setzen", "geheim"], &rot(77, "wb.nicht_erhoeht: x")).as_deref(),
        Some("wb vorgabe setzen unbekannt abgelehnt: wb.nicht_erhoeht")
    );
    for zeile in [
        "wb.aufruf: x",
        "wb.vorgabe_url: x",
        "wb.system: x",
        "wb.ort_fremd: x",
        "/etc/passwd: x",
        "anna",
        "",
    ] {
        assert_eq!(
            ablehnung_zeile(&["setzen", "repo-projekt"], &rot(1, zeile)),
            None,
            "{zeile}"
        );
    }
    let ok = rot(0, "wb.nicht_erhoeht: x");
    assert_eq!(ablehnung_zeile(&["setzen", "zielrepo"], &ok), None);
    assert_eq!(
        ablehnung_zeile(&["zeigen"], &rot(1, "wb.nicht_erhoeht: x")),
        None
    );
    assert_eq!(mit_konto("z", Some(1000), None), "z (konto uid 1000)");
    assert_eq!(
        mit_konto("z", None, Some("S-1-5-21-1-2-3-1001")),
        "z (konto sid S-1-5-21-1-2-3-1001)"
    );
    assert_eq!(mit_konto("z", None, None), "z (konto unbekannt)");
}
