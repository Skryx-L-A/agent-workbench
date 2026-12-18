use super::*;
use crate::wb::probe::{HARNESS_DATEI, INSTALLATION};
use std::cell::RefCell;
use std::collections::BTreeMap;

const PFAD: &str = "C:\\ProgramData\\agent-workbench\\admin\\harness.json";
const PI_ORDNER: &str = "C:\\Program Files\\pi";
const PI: &str = "C:\\Program Files\\pi\\pi.exe";

/// A machine for the tests: the files by path, every step written down.
struct Maschine {
    erhoeht: Result<bool, Ende>,
    lesen: Option<Ende>,
    dateien: RefCell<BTreeMap<String, Vec<u8>>>,
    anlegen: Option<Fehler>,
    ersetzen: Option<Ende>,
    /// After the rename the file reads as these bytes (a machine that changes the file meanwhile).
    nachher: Option<Vec<u8>>,
    ablauf: RefCell<Vec<String>>,
}

impl Maschine {
    fn mit(datei: Option<&str>) -> Self {
        let mut dateien = BTreeMap::new();
        if let Some(d) = datei {
            dateien.insert(PFAD.to_owned(), d.as_bytes().to_vec());
        }
        Self {
            erhoeht: Ok(true),
            lesen: None,
            dateien: RefCell::new(dateien),
            anlegen: None,
            ersetzen: None,
            nachher: None,
            ablauf: RefCell::new(Vec::new()),
        }
    }

    fn inhalt(&self) -> Option<Value> {
        self.dateien
            .borrow()
            .get(PFAD)
            .map(|b| serde_json::from_slice(b).expect("json"))
    }
}

impl Schreiber for Maschine {
    fn erhoeht(&self) -> Result<bool, Ende> {
        self.erhoeht
    }
    fn installation(&self) -> Result<String, Ende> {
        Ok(INSTALLATION.to_owned())
    }
    fn harness_pfad(&self) -> Result<String, Ende> {
        Ok(PFAD.to_owned())
    }
    fn harness_lesen(&self, pfad: &str) -> Result<Option<Vec<u8>>, Ende> {
        self.ablauf.borrow_mut().push(format!("lesen {pfad}"));
        if let Some(e) = self.lesen {
            return Err(e);
        }
        Ok(self.dateien.borrow().get(pfad).cloned())
    }
    fn neu_anlegen(&self, pfad: &str, bytes: &[u8]) -> Result<(), Fehler> {
        self.ablauf.borrow_mut().push(format!("anlegen {pfad}"));
        if let Some(f) = self.anlegen {
            return Err(f);
        }
        if self.dateien.borrow().contains_key(pfad) {
            return Err(Fehler::Rest);
        }
        self.dateien
            .borrow_mut()
            .insert(pfad.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn ersetzen(&self, von: &str, nach: &str) -> Result<(), Ende> {
        self.ablauf
            .borrow_mut()
            .push(format!("ersetzen {von} {nach}"));
        let mut d = self.dateien.borrow_mut();
        let b = d.remove(von).expect("the new file");
        if let Some(e) = self.ersetzen {
            return Err(e);
        }
        d.insert(nach.to_owned(), self.nachher.clone().unwrap_or(b));
        Ok(())
    }
}

fn neu() -> String {
    format!("{PFAD}{NEU}")
}

#[test]
fn the_call() {
    assert_eq!(
        aufruf(&["pi", PI, "--ordner", PI_ORDNER]),
        Ok(Aufruf {
            name: "pi".to_owned(),
            programm: PI.to_owned(),
            ordner: vec![PI_ORDNER.to_owned()],
        })
    );
    assert_eq!(aufruf(&["pi", PI]).map(|a| a.ordner.len()), Ok(0));
    for a in [
        &[][..],
        &["pi"],
        &["pi", PI, "--ordner"],
        &["pi", PI, "--x", PI_ORDNER],
        &["pi", PI, "--ordner", "--ordner"],
        &["--ordner", PI],
        &["pi", "--ordner", PI_ORDNER],
    ] {
        assert_eq!(aufruf(a), Err(Ende::Aufruf), "{a:?}");
    }
    let m = Maschine::mit(None);
    assert_eq!(ausfuehren(&["harnes", "pi", PI], &m).rc, 64);
    assert_eq!(ausfuehren(&["harness", "pi"], &m).rc, 64);
    assert!(m.ablauf.borrow().is_empty(), "nothing is read");
}

#[test]
fn a_new_file_is_made_and_checked_again() {
    let m = Maschine::mit(None);
    let e = ausfuehren(&["harness", "pi", PI, "--ordner", PI_ORDNER], &m);
    assert_eq!(e.rc, 0, "{e:?}");
    assert_eq!(e.strom, Strom::Stdout);
    assert_eq!(e.zeilen, vec![GESETZT.to_owned()]);
    assert_eq!(
        m.inhalt(),
        Some(
            serde_json::json!({"fassung": 1, "harness": {"pi": PI}, "programmordner": [PI_ORDNER]})
        )
    );
    assert_eq!(
        *m.ablauf.borrow(),
        vec![
            format!("lesen {PFAD}"),
            format!("anlegen {}", neu()),
            format!("ersetzen {} {PFAD}", neu()),
            format!("lesen {PFAD}"),
        ]
    );
    assert!(!m.dateien.borrow().contains_key(&neu()));
}

#[test]
fn an_existing_file_keeps_its_harnesses_and_folders() {
    let m = Maschine::mit(Some(HARNESS_DATEI));
    // the folder of copilot again, in other case: not twice
    let e = ausfuehren(
        &[
            "harness",
            "pi",
            PI,
            "--ordner",
            PI_ORDNER,
            "--ordner",
            "c:\\program files\\nodejs\\node_modules\\@github\\copilot",
        ],
        &m,
    );
    assert_eq!(e.rc, 0, "{e:?}");
    let inhalt = m.inhalt().expect("file");
    assert_eq!(inhalt["harness"]["pi"], PI);
    assert!(inhalt["harness"]["copilot"].is_string());
    assert_eq!(
        inhalt["programmordner"],
        serde_json::json!([
            "C:\\Program Files\\nodejs\\node_modules\\@github\\copilot",
            PI_ORDNER
        ])
    );
    // the same harness again: replaced, not added
    let e = ausfuehren(&["harness", "pi", "C:\\Program Files\\pi\\neu.exe"], &m);
    assert_eq!(e.rc, 0, "{e:?}");
    let inhalt = m.inhalt().expect("file");
    assert_eq!(inhalt["harness"]["pi"], "C:\\Program Files\\pi\\neu.exe");
    assert_eq!(inhalt["harness"].as_object().map(Map::len), Some(2));
}

#[test]
fn a_broken_or_unsafe_file_is_never_written_over() {
    let m = Maschine::mit(Some("{\"fassung\":1}"));
    let e = ausfuehren(&["harness", "pi", PI, "--ordner", PI_ORDNER], &m);
    assert_eq!(e, Ende::HarnessForm.ergebnis());
    assert_eq!(
        m.dateien.borrow().get(PFAD).map(Vec::as_slice),
        Some(&b"{\"fassung\":1}"[..])
    );
    let mut m = Maschine::mit(Some(HARNESS_DATEI));
    m.lesen = Some(Ende::HarnessUnsicher);
    let e = ausfuehren(&["harness", "pi", PI, "--ordner", PI_ORDNER], &m);
    assert_eq!(e, Ende::HarnessUnsicher.ergebnis());
    assert_eq!(m.ablauf.borrow().len(), 1, "only read");
}

#[test]
fn a_new_content_against_the_form_writes_nothing() {
    for a in [
        // a harness the contract does not know
        &["harness", "emacs", PI, "--ordner", PI_ORDNER][..],
        // a program outside its folders
        &["harness", "pi", "D:\\pi.exe", "--ordner", PI_ORDNER],
        // a new file without a folder
        &["harness", "pi", PI],
        // a folder in the installation
        &["harness", "pi", PI, "--ordner", INSTALLATION],
    ] {
        let m = Maschine::mit(None);
        let e = ausfuehren(a, &m);
        assert_eq!(e, Fehler::Wert.ergebnis(), "{a:?}");
        assert_eq!(e.rc, 65);
        assert!(m.dateien.borrow().is_empty(), "{a:?}");
    }
}

#[test]
fn not_elevated_ends_with_77_before_anything_is_read() {
    let mut m = Maschine::mit(None);
    m.erhoeht = Ok(false);
    assert_eq!(
        ausfuehren(&["harness", "pi", PI, "--ordner", PI_ORDNER], &m).rc,
        77
    );
    m.erhoeht = Err(Ende::System);
    assert_eq!(
        ausfuehren(&["harness", "pi", PI, "--ordner", PI_ORDNER], &m).rc,
        70
    );
    assert!(m.ablauf.borrow().is_empty());
}

#[test]
fn the_ends_of_writing() {
    let a = ["harness", "pi", PI, "--ordner", PI_ORDNER];
    // a new file of an earlier call
    let m = Maschine::mit(None);
    m.dateien.borrow_mut().insert(neu(), b"x".to_vec());
    assert_eq!(ausfuehren(&a, &m), Fehler::Rest.ergebnis());
    assert!(!m.dateien.borrow().contains_key(PFAD));
    // the creation fails
    let mut m = Maschine::mit(Some(HARNESS_DATEI));
    m.anlegen = Some(Ende::PaketordnerUnsicher.into());
    assert_eq!(ausfuehren(&a, &m), Ende::PaketordnerUnsicher.ergebnis());
    // the rename fails: the old file stays
    let mut m = Maschine::mit(Some(HARNESS_DATEI));
    m.ersetzen = Some(Ende::System);
    assert_eq!(ausfuehren(&a, &m).rc, 70);
    assert_eq!(
        m.dateien.borrow().get(PFAD).map(Vec::as_slice),
        Some(HARNESS_DATEI.as_bytes())
    );
    // the file read again fails its reader
    let mut m = Maschine::mit(None);
    m.nachher = Some(b"{}".to_vec());
    let e = ausfuehren(&a, &m);
    assert_eq!(e, Fehler::Nachpruefung.ergebnis());
    assert_eq!(e.rc, 70);
}

#[test]
fn the_ends_of_the_creation() {
    assert_eq!(neu_fehler(winsys::Fehler::Besteht), Fehler::Rest);
    assert_eq!(
        neu_fehler(winsys::Fehler::Fehlt),
        Fehler::Ende(Ende::PaketordnerFehlt)
    );
    for f in [
        winsys::Fehler::Umgelenkt,
        winsys::Fehler::Art,
        winsys::Fehler::Fremd,
        winsys::Fehler::Offen,
    ] {
        assert_eq!(
            neu_fehler(f),
            Fehler::Ende(Ende::PaketordnerUnsicher),
            "{f:?}"
        );
    }
    assert_eq!(
        neu_fehler(winsys::Fehler::Volume),
        Fehler::Ende(Ende::OrtFremd)
    );
    assert_eq!(
        neu_fehler(winsys::Fehler::System),
        Fehler::Ende(Ende::System)
    );
}

#[test]
fn every_line_is_ascii_and_short() {
    for f in [Fehler::Wert, Fehler::Rest, Fehler::Nachpruefung] {
        let e = f.ergebnis();
        assert_eq!(e.strom, Strom::Stderr);
        for z in &e.zeilen {
            assert!(z.is_ascii() && z.len() <= 200, "{z}");
        }
    }
    assert!(GESETZT.is_ascii() && GESETZT.len() <= 200);
}

/// The real machine outside Windows: every call of `winsys` fails, nothing is written.
#[cfg(not(windows))]
#[test]
fn the_real_machine_outside_windows_writes_nothing() {
    assert!(Schreiber::harness_pfad(&Echt).is_err());
    assert!(Schreiber::neu_anlegen(&Echt, "C:\\x\\harness.json.neu", b"{}").is_err());
}
