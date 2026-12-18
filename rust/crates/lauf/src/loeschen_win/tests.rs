//! `einschluss-loeschen` against a stand-in of the system: one case per row of the exit table of the contract, the second form
//! `--schluessel`, the cases `aufruf-loeschen-*` of the contract, and the rule "only after `{"ok":true}`": on every other answer
//! no grant, no window grant and no profile is touched. The stand-in writes each call of the system into a log; a case checks the
//! log, so a step that runs too early or not at all turns it red.

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;

use serde_json::Value;

use super::{
    LoeschSystem, Loeschfehler, Stelle, Ziel, aufruf, loeschen, loeschen_gefangen, panik_zeile,
    urteil,
};
use crate::ablauf_win::steuer::Steuerweg;

const PROJEKT: &str = r"C:\Users\beispiel\Projekte\projekt";
const OK: &str = r#"{"ok":true}"#;
const LAUF_LEBT: &str = r#"{"ok":false,"code":"dienst.lauf_lebt"}"#;
const AUSNAHME: &str = r#"{"ok":false,"code":"dienst.ausnahme_bleibt"}"#;
const SID: &str = "S-1-15-2-1-2-3-4-5-6-7";
const NAME: &str = "wb.0123456789abcdef0123456789abcdef";

/// The stand-in. `antwort` is the answer of the service (`None`: no answer); each flag makes one call fail.
#[allow(clippy::struct_excessive_bools)]
struct Welt {
    log: Rc<RefCell<Vec<String>>>,
    endpfad: String,
    oeffnen: bool,
    umgelenkt: bool,
    dienst: bool,
    antwort: Option<String>,
    endpfad_da: bool,
    schluessel_da: bool,
    container_da: bool,
    freigaben: bool,
    objekte: bool,
    fenster: bool,
    profil: bool,
    /// Taking out the grants panics (an unexpected state of the system layer).
    panik: bool,
}

impl Welt {
    fn neu() -> Self {
        Welt {
            log: Rc::default(),
            endpfad: format!(r"\\?\{PROJEKT}"),
            oeffnen: true,
            umgelenkt: false,
            dienst: true,
            antwort: Some(OK.to_owned()),
            endpfad_da: true,
            schluessel_da: true,
            container_da: true,
            freigaben: true,
            objekte: true,
            fenster: true,
            profil: true,
            panik: false,
        }
    }

    fn mit_antwort(mut self, a: &str) -> Self {
        self.antwort = Some(a.to_owned());
        self
    }

    fn log(&self) -> Vec<String> {
        self.log.borrow().clone()
    }

    fn schreib(&self, z: String) {
        self.log.borrow_mut().push(z);
    }
}

/// The key the starter forms from a final path: the pure rule of `winsys`, as `winsys::ordner_schluessel_von` uses it.
fn schluessel_von(endpfad: &str) -> String {
    let ohne = endpfad.strip_prefix(r"\\?\").unwrap_or(endpfad);
    winsys::ordner_schluessel(ohne).expect("key")
}

struct Steuer {
    log: Rc<RefCell<Vec<String>>>,
    antwort: Option<String>,
}

impl Steuerweg for Steuer {
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
        self.log
            .borrow_mut()
            .push(format!("anfrage {}", String::from_utf8_lossy(zeile)));
        self.antwort.clone().map(String::into_bytes)
    }
}

impl LoeschSystem for Welt {
    type Griff = String;
    type Steuer = Steuer;

    fn ordner_oeffnen(&self, pfad: &str) -> Option<String> {
        self.schreib(format!("oeffnen {pfad}"));
        self.oeffnen.then(|| self.endpfad.clone())
    }
    fn nicht_umgelenkt(&self, _pfad: &str, _griff: &String) -> bool {
        !self.umgelenkt
    }
    fn endpfad(&self, griff: &String) -> Option<String> {
        self.endpfad_da.then(|| griff.clone())
    }
    fn schluessel(&self, griff: &String) -> Option<String> {
        self.schluessel_da.then(|| schluessel_von(griff))
    }
    fn container(&self, schluessel: &str) -> Option<super::Container> {
        self.schreib(format!("container {schluessel}"));
        self.container_da.then(|| super::Container {
            name: NAME.to_owned(),
            sid: SID.to_owned(),
        })
    }
    fn steuer_oeffnen(&self) -> Option<Steuer> {
        self.dienst.then(|| Steuer {
            log: Rc::clone(&self.log),
            antwort: self.antwort.clone(),
        })
    }
    fn freigaben_entfernen(&self, sid: &str, arbeitsordner: &str) -> bool {
        self.schreib(format!("freigaben {sid} {arbeitsordner}"));
        assert!(!self.panik, "stand-in: panic in the grants");
        self.freigaben
    }
    fn objekte_entziehen(&self, sid: &str, arbeitsordner: &str) -> bool {
        self.schreib(format!("freigaben objekte {sid} {arbeitsordner}"));
        self.objekte
    }
    fn speicher_entfernen(&self, sid: &str) -> bool {
        self.schreib(format!("freigaben speicher {sid}"));
        assert!(!self.panik, "stand-in: panic in the stores");
        self.freigaben
    }
    fn fenster_entfernen(&self, sid: &str) -> bool {
        self.schreib(format!("fenster {sid}"));
        self.fenster
    }
    fn profil_loeschen(&self, name: &str) -> bool {
        self.schreib(format!("profil {name}"));
        self.profil
    }
}

fn args(a: &[&str]) -> Vec<OsString> {
    a.iter().map(OsString::from).collect()
}

fn projekt_args() -> Vec<OsString> {
    args(&[PROJEKT])
}

/// The log lines that change something: grants, window grant, profile.
fn aenderungen(log: &[String]) -> Vec<&String> {
    log.iter()
        .filter(|z| {
            z.starts_with("freigaben") || z.starts_with("fenster") || z.starts_with("profil")
        })
        .collect()
}

fn anfragen(log: &[String]) -> usize {
    log.iter().filter(|z| z.starts_with("anfrage")).count()
}

// ---- Exit 0 ---------------------------------------------------------------------------------------------------------------

/// Exit 0 (`aufruf-loeschen-gelingt`): the request with the key of the final path, then grants (working folder in its final
/// form, no program folder), window grant and profile, in that order.
#[test]
fn gelingt_loescht_nach_ok_in_der_reihenfolge() {
    let w = Welt::neu();
    assert_eq!(loeschen(&w, &projekt_args()), Ok(()));
    let s = schluessel_von(PROJEKT);
    assert_eq!(
        w.log(),
        vec![
            format!("oeffnen {PROJEKT}"),
            format!("container {s}"),
            format!(r#"anfrage {{"op":"projekt_loeschen","ordner":"{s}"}}"#),
            format!("freigaben {SID} {PROJEKT}"),
            format!("freigaben objekte {SID} {PROJEKT}"),
            format!("fenster {SID}"),
            format!("profil {NAME}"),
        ]
    );
}

/// Exit 0, repeatable: the service answers `{"ok":true}` again for a project that is missing, and each removal counts a missing
/// entry as success, so a second call ends with 0 and does the same calls.
#[test]
fn zweiter_aufruf_ist_erfolg() {
    let w = Welt::neu();
    assert_eq!(loeschen(&w, &projekt_args()), Ok(()));
    let erster = w.log();
    w.log.borrow_mut().clear();
    assert_eq!(loeschen(&w, &projekt_args()), Ok(()));
    assert_eq!(w.log(), erster);
}

/// The key follows the final path, not the spelling of the call: a call in another spelling whose handle gives the stored
/// spelling sends the key of the stored spelling (addendum of 30.11.2026).
#[test]
fn schluessel_vom_endpfad_nicht_vom_aufruf() {
    let mut w = Welt::neu();
    w.endpfad = format!(r"\\?\{PROJEKT}");
    assert_eq!(
        loeschen(&w, &args(&[r"c:\users\beispiel\projekte\projekt"])),
        Ok(())
    );
    let s = schluessel_von(PROJEKT);
    assert!(
        w.log().contains(&format!(
            r#"anfrage {{"op":"projekt_loeschen","ordner":"{s}"}}"#
        )),
        "{:?}",
        w.log()
    );
}

/// The test vector `fallregel.txt` of the contract: each line with a key sends exactly that key when the handle gives that path;
/// each refused line ends with 65 before any call of the system.
#[test]
fn testvektor_fallregel() {
    let pfad = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec/windows-einschluss/fallregel.txt");
    let text = std::fs::read_to_string(pfad).expect("fallregel.txt");
    let (mut mit, mut ohne) = (0, 0);
    for (nr, zeile) in text.lines().enumerate() {
        let z: Value = serde_json::from_str(zeile).expect("line");
        let p = z["pfad"].as_str().expect("pfad");
        let mut w = Welt::neu();
        w.endpfad = format!(r"\\?\{p}");
        let ergebnis = loeschen(&w, &args(&[p]));
        if let Some(s) = z["schluessel"].as_str() {
            assert_eq!(ergebnis, Ok(()), "line {}", nr + 1);
            assert!(
                w.log().contains(&format!(
                    r#"anfrage {{"op":"projekt_loeschen","ordner":"{s}"}}"#
                )),
                "line {}",
                nr + 1
            );
            mit += 1;
        } else {
            assert_eq!(z["erwartet"], "abgelehnt", "line {}", nr + 1);
            assert_eq!(ergebnis, Err(Loeschfehler::OrdnerForm), "line {}", nr + 1);
            assert_eq!(w.log(), Vec::<String>::new(), "line {}", nr + 1);
            ohne += 1;
        }
    }
    assert!(mit >= 8 && ohne >= 2, "{mit} {ohne}");
}

// ---- The second form --schluessel -----------------------------------------------------------------------------------------

/// `--schluessel <key>`: the request with exactly this key, then the entries on the certificate stores, window grant and
/// profile; no folder is opened, no enclosure file read and no grant on a folder taken out (K2).
#[test]
fn schluessel_form_ohne_ordnerfreigaben() {
    let w = Welt::neu();
    let s = "ab".repeat(32);
    assert_eq!(loeschen(&w, &args(&["--schluessel", &s])), Ok(()));
    assert_eq!(
        w.log(),
        vec![
            format!("container {s}"),
            format!(r#"anfrage {{"op":"projekt_loeschen","ordner":"{s}"}}"#),
            format!("freigaben speicher {SID}"),
            format!("fenster {SID}"),
            format!("profil {NAME}"),
        ]
    );
}

/// `--schluessel <key>`: when the entries on the certificate stores cannot be taken out, the program ends with 70
/// `stelle=freigaben`, and window grant and profile stay (a second call takes them out).
#[test]
fn schluessel_form_speicher_scheitert() {
    let mut w = Welt::neu();
    w.freigaben = false;
    let s = "ab".repeat(32);
    assert_eq!(
        loeschen(&w, &args(&["--schluessel", &s])),
        Err(Loeschfehler::Intern(Stelle::Freigaben))
    );
    assert_eq!(
        aenderungen(&w.log()),
        vec![&format!("freigaben speicher {SID}")]
    );
}

/// A panic in the removal (the case of the VM block of 12.12.2026: exit 101 after the stores) ends as 70 `stelle=panik`, in both
/// forms, and window grant and profile stay; [`loeschen`] alone would end with the panic. A second call without the panic ends
/// with 0 and takes the rest out (repeatable).
#[test]
fn panik_ist_70_und_der_rest_bleibt() {
    let s = "ab".repeat(32);
    for (a, erwartet, zahl) in [
        (
            args(&["--schluessel", &s]),
            format!("freigaben speicher {SID}"),
            3,
        ),
        (projekt_args(), format!("freigaben {SID} {PROJEKT}"), 4),
    ] {
        let mut w = Welt::neu();
        w.panik = true;
        let roh = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loeschen(&w, &a)));
        assert!(roh.is_err(), "the stand-in panics without the belt");
        w.log.borrow_mut().clear();
        assert_eq!(
            loeschen_gefangen(&w, &a),
            Err(Loeschfehler::Intern(Stelle::Panik))
        );
        assert_eq!(aenderungen(&w.log()), vec![&erwartet]);
        assert_eq!(
            Loeschfehler::Intern(Stelle::Panik).zeile(),
            "loeschen.intern: interner Fehler (stelle=panik)\n"
        );
        w.panik = false;
        w.log.borrow_mut().clear();
        assert_eq!(loeschen_gefangen(&w, &a), Ok(()));
        assert_eq!(aenderungen(&w.log()).len(), zahl, "{:?}", w.log());
    }
}

/// Without a panic the belt changes nothing: the same calls and the same result as [`loeschen`], for success and for a fault.
#[test]
fn gefangen_ohne_panik_wie_loeschen() {
    for fenster in [true, false] {
        let mut w = Welt::neu();
        w.fenster = fenster;
        let roh = loeschen(&w, &projekt_args());
        let erster = w.log();
        w.log.borrow_mut().clear();
        assert_eq!(loeschen_gefangen(&w, &projekt_args()), roh);
        assert_eq!(w.log(), erster);
    }
}

/// The line of the panic hook names the last part of the source file and the line, never a folder (of a person or of the build
/// machine) and never the message.
#[test]
fn panik_zeile_nur_datei_und_zeile() {
    assert_eq!(
        panik_zeile(Some((
            "/home/bau/.cargo/registry/src/x/serde_json/src/de.rs",
            12
        ))),
        "loeschen.panik: ort=de.rs:12\n"
    );
    assert_eq!(
        panik_zeile(Some((r"crates\winsys\src\liste.rs", 111))),
        "loeschen.panik: ort=liste.rs:111\n"
    );
    assert_eq!(
        panik_zeile(Some(("liste.rs", 1))),
        "loeschen.panik: ort=liste.rs:1\n"
    );
    assert_eq!(panik_zeile(None), "loeschen.panik: ort=unbekannt\n");
}

/// `--schluessel` with a key out of form is 65 before any call: upper case, 63 and 65 characters, a non-hex letter.
#[test]
fn schluessel_ausser_form_ist_65() {
    for s in [
        "AB".repeat(32),
        "a".repeat(63),
        "a".repeat(65),
        format!("{}g", "a".repeat(63)),
    ] {
        let w = Welt::neu();
        assert_eq!(
            loeschen(&w, &args(&["--schluessel", &s])),
            Err(Loeschfehler::OrdnerForm),
            "{s}"
        );
        assert_eq!(w.log(), Vec::<String>::new());
    }
}

// ---- Exit 64 --------------------------------------------------------------------------------------------------------------

/// Exit 64 (`aufruf-loeschen-zwei-argumente`): no argument, two paths, three arguments, `--schluessel` without a key; nothing is
/// called.
#[test]
fn falsche_zahl_ist_64() {
    for a in [
        args(&[]),
        args(&[r"C:\a", r"C:\b"]),
        args(&["--schluessel", &"a".repeat(64), "x"]),
        args(&[r"C:\a", "--schluessel"]),
    ] {
        let w = Welt::neu();
        let e = loeschen(&w, &a).expect_err("64");
        assert_eq!(e, Loeschfehler::Aufruf);
        assert_eq!(e.exitcode(), 64);
        assert_eq!(e.zeile(), "loeschen.aufruf: genau ein Pfad erwartet\n");
        assert_eq!(w.log(), Vec::<String>::new());
    }
    // `--schluessel` alone is one argument, not a path: 65
    assert_eq!(
        aufruf(&args(&["--schluessel"])),
        Err(Loeschfehler::OrdnerForm)
    );
}

// ---- Exit 65 --------------------------------------------------------------------------------------------------------------

/// Exit 65 for a path without the form of a Windows path, before any call: relative, POSIX, UNC, device path, drive root.
#[test]
fn pfad_ausser_form_ist_65() {
    for p in [
        "projekt",
        "/srv/projekt",
        r"\\server\teil\p",
        r"\\?\C:\p",
        r"C:\",
        r"C:\a:b",
    ] {
        let w = Welt::neu();
        let e = loeschen(&w, &args(&[p])).expect_err(p);
        assert_eq!(e, Loeschfehler::OrdnerForm, "{p}");
        assert_eq!(e.zeile(), "loeschen.ordner_form: Arbeitsordner ungueltig\n");
        assert_eq!(w.log(), Vec::<String>::new(), "{p}");
    }
}

/// Exit 65 when the folder cannot be opened (missing, no folder, no right), and when it is redirected; no request goes out.
#[test]
fn ordner_fehlt_oder_umgelenkt_ist_65() {
    let mut w = Welt::neu();
    w.oeffnen = false;
    assert_eq!(loeschen(&w, &projekt_args()), Err(Loeschfehler::OrdnerForm));
    assert_eq!(anfragen(&w.log()), 0);

    let mut w = Welt::neu();
    w.umgelenkt = true;
    assert_eq!(loeschen(&w, &projekt_args()), Err(Loeschfehler::OrdnerForm));
    assert_eq!(anfragen(&w.log()), 0);
}

// ---- Exit 69 --------------------------------------------------------------------------------------------------------------

/// Exit 69 when the account of the service is unknown and when the pipe gives no answer; nothing changes.
#[test]
fn dienst_fehlt_ist_69() {
    let mut w = Welt::neu();
    w.dienst = false;
    let e = loeschen(&w, &projekt_args()).expect_err("69");
    assert_eq!(e.exitcode(), 69);
    assert_eq!(
        e.zeile(),
        "loeschen.dienst_fehlt: Plattformdienst nicht erreichbar\n"
    );
    assert_eq!(aenderungen(&w.log()), Vec::<&String>::new());

    let mut w = Welt::neu();
    w.antwort = None;
    assert_eq!(
        loeschen(&w, &projekt_args()),
        Err(Loeschfehler::DienstFehlt)
    );
    assert_eq!(anfragen(&w.log()), 1);
    assert_eq!(aenderungen(&w.log()), Vec::<&String>::new());
}

// ---- Exit 75 --------------------------------------------------------------------------------------------------------------

/// Exit 75 `loeschen.lauf_lebt` (`aufruf-loeschen-lauf-lebt`): everything stays, no grant, window grant or profile is touched.
#[test]
fn lauf_lebt_ist_75_und_alles_bleibt() {
    for a in [projekt_args(), args(&["--schluessel", &"c".repeat(64)])] {
        let w = Welt::neu().mit_antwort(LAUF_LEBT);
        let e = loeschen(&w, &a).expect_err("75");
        assert_eq!(e.exitcode(), 75);
        assert_eq!(e.zeile(), "loeschen.lauf_lebt: Lauf lebt noch\n");
        assert_eq!(anfragen(&w.log()), 1);
        assert_eq!(
            aenderungen(&w.log()),
            Vec::<&String>::new(),
            "{:?}",
            w.log()
        );
    }
}

/// Exit 75 `loeschen.ausnahme_bleibt` (`aufruf-loeschen-helfer-fehlt`): exception and block stand at the service, and grants
/// and profile stay as well.
#[test]
fn ausnahme_bleibt_ist_75_und_alles_bleibt() {
    for a in [projekt_args(), args(&["--schluessel", &"c".repeat(64)])] {
        let w = Welt::neu().mit_antwort(AUSNAHME);
        let e = loeschen(&w, &a).expect_err("75");
        assert_eq!(e.exitcode(), 75);
        assert_eq!(
            e.zeile(),
            "loeschen.ausnahme_bleibt: Ausnahme nicht entfernt, Sperre bleibt\n"
        );
        assert_eq!(
            aenderungen(&w.log()),
            Vec::<&String>::new(),
            "{:?}",
            w.log()
        );
    }
}

// ---- Exit 70 --------------------------------------------------------------------------------------------------------------

/// Exit 70 for every other answer: `dienst.intern` (the delivered build before N1, switch EP3), another code, a further field,
/// `ok` as text, no JSON, empty. Nothing changes.
#[test]
fn andere_antwort_ist_70_und_alles_bleibt() {
    for a in [
        r#"{"ok":false,"code":"dienst.intern"}"#,
        r#"{"ok":false,"code":"dienst.projekt_unbekannt"}"#,
        r#"{"ok":true,"sid":"S-1-15-2-1-2-3-4-5-6-7"}"#,
        r#"{"ok":"true"}"#,
        r#"{"ok":false,"code":"dienst.lauf_lebt","x":1}"#,
        "ok",
        "",
    ] {
        let w = Welt::neu().mit_antwort(a);
        let e = loeschen(&w, &projekt_args()).expect_err(a);
        assert_eq!(e, Loeschfehler::Intern(Stelle::Antwort), "{a}");
        assert_eq!(e.exitcode(), 70);
        assert_eq!(
            e.zeile(),
            "loeschen.intern: interner Fehler (stelle=antwort)\n"
        );
        assert_eq!(aenderungen(&w.log()), Vec::<&String>::new(), "{a}");
    }
}

/// Exit 70 when a removal after `{"ok":true}` fails; the first fault ends the program (a second call takes the rest out). The
/// line names the removal that failed.
#[test]
fn entfernen_scheitert_ist_70() {
    // the entry on the objects of the person is tried also when the folders failed, and its own failure is the same fault
    for objekte in [false, true] {
        let mut w = Welt::neu();
        (w.freigaben, w.objekte) = (!objekte, objekte);
        assert_eq!(
            loeschen(&w, &projekt_args()),
            Err(Loeschfehler::Intern(Stelle::Freigaben))
        );
        assert_eq!(
            aenderungen(&w.log()),
            [
                &format!("freigaben {SID} {PROJEKT}"),
                &format!("freigaben objekte {SID} {PROJEKT}")
            ]
        );
    }

    let mut w = Welt::neu();
    w.fenster = false;
    assert_eq!(
        loeschen(&w, &projekt_args()),
        Err(Loeschfehler::Intern(Stelle::Fenster))
    );
    assert_eq!(aenderungen(&w.log()).len(), 3);

    let mut w = Welt::neu();
    w.profil = false;
    assert_eq!(
        loeschen(&w, &projekt_args()),
        Err(Loeschfehler::Intern(Stelle::Profil))
    );
    assert_eq!(aenderungen(&w.log()).len(), 4);
}

/// Exit 70 before the request: the final path, the key or the container is missing. The line names the place; no request goes
/// out and nothing changes.
#[test]
fn vor_der_anfrage_ist_70_mit_stelle() {
    let mut w = Welt::neu();
    w.endpfad_da = false;
    assert_eq!(
        loeschen(&w, &projekt_args()),
        Err(Loeschfehler::Intern(Stelle::Endpfad))
    );
    assert_eq!(anfragen(&w.log()), 0);
    assert_eq!(aenderungen(&w.log()), Vec::<&String>::new());

    let mut w = Welt::neu();
    w.schluessel_da = false;
    assert_eq!(
        loeschen(&w, &projekt_args()),
        Err(Loeschfehler::Intern(Stelle::Schluessel))
    );
    assert_eq!(anfragen(&w.log()), 0);
    assert_eq!(aenderungen(&w.log()), Vec::<&String>::new());

    for a in [projekt_args(), args(&["--schluessel", &"c".repeat(64)])] {
        let mut w = Welt::neu();
        w.container_da = false;
        assert_eq!(
            loeschen(&w, &a),
            Err(Loeschfehler::Intern(Stelle::Container))
        );
        assert_eq!(anfragen(&w.log()), 0);
        assert_eq!(aenderungen(&w.log()), Vec::<&String>::new());
    }
}

/// The line of 70 per place: the fixed code and reason, then `(stelle=<wort>)` with one word of a fixed list; ASCII, no path, no
/// SID, no name. Every place has its own word.
#[test]
fn zeile_nennt_die_stelle() {
    let mut woerter = Vec::new();
    for s in Stelle::ALLE {
        let z = Loeschfehler::Intern(s).zeile();
        assert_eq!(
            z,
            format!("loeschen.intern: interner Fehler (stelle={})\n", s.wort())
        );
        assert!(z.is_ascii());
        assert!(
            s.wort().bytes().all(|b| b.is_ascii_lowercase()),
            "{}",
            s.wort()
        );
        for verboten in [PROJEKT, SID, NAME, "\\", "S-1-"] {
            assert!(!z.contains(verboten), "{z}");
        }
        woerter.push(s.wort());
    }
    let mut einmal = woerter.clone();
    einmal.sort_unstable();
    einmal.dedup();
    assert_eq!(einmal.len(), woerter.len(), "{woerter:?}");
}

// ---- Pure parts -----------------------------------------------------------------------------------------------------------

#[test]
fn aufruf_formen() {
    assert_eq!(
        aufruf(&projekt_args()),
        Ok(Ziel::Ordner(PROJEKT.to_owned()))
    );
    let s = "0".repeat(64);
    assert_eq!(
        aufruf(&args(&["--schluessel", &s])),
        Ok(Ziel::Schluessel(s.clone()))
    );
    // the flag counts only in front
    assert_eq!(
        aufruf(&args(&[&s, "--schluessel"])),
        Err(Loeschfehler::Aufruf)
    );
}

#[test]
fn urteil_nur_exakt() {
    assert_eq!(urteil(OK.as_bytes()), Ok(()));
    assert_eq!(urteil(br#"{ "ok" : true }"#), Ok(()));
    assert_eq!(urteil(LAUF_LEBT.as_bytes()), Err(Loeschfehler::LaufLebt));
    assert_eq!(
        urteil(AUSNAHME.as_bytes()),
        Err(Loeschfehler::AusnahmeBleibt)
    );
    assert_eq!(
        urteil(br#"{"ok":false}"#),
        Err(Loeschfehler::Intern(Stelle::Antwort))
    );
}

/// The exit table of the contract, row by row.
#[test]
fn exit_tabelle() {
    let zeilen = [
        (
            Loeschfehler::Aufruf,
            64,
            "loeschen.aufruf: genau ein Pfad erwartet",
        ),
        (
            Loeschfehler::OrdnerForm,
            65,
            "loeschen.ordner_form: Arbeitsordner ungueltig",
        ),
        (
            Loeschfehler::DienstFehlt,
            69,
            "loeschen.dienst_fehlt: Plattformdienst nicht erreichbar",
        ),
        (
            Loeschfehler::LaufLebt,
            75,
            "loeschen.lauf_lebt: Lauf lebt noch",
        ),
        (
            Loeschfehler::AusnahmeBleibt,
            75,
            "loeschen.ausnahme_bleibt: Ausnahme nicht entfernt, Sperre bleibt",
        ),
        (
            Loeschfehler::Intern(Stelle::Antwort),
            70,
            "loeschen.intern: interner Fehler (stelle=antwort)",
        ),
    ];
    for (f, code, zeile) in zeilen {
        assert_eq!(f.exitcode(), code);
        assert_eq!(f.zeile(), format!("{zeile}\n"));
        assert!(f.zeile().is_ascii());
    }
}
