//! Steps 5d and 8 under Windows against a stand-in of the folder `gespraeche` in memory ([`Welt`]): the code of every refusal,
//! the order of the points of 5d, the folders and the file step 8 makes, and the renaming without replacing. The stand-in is
//! also the conversation of the stand-in of the whole order (`ablauf_win/tests.rs`).

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;

/// The folder `gespraeche` of the tests (as `lauf.json` of the tests of the order names it).
pub(crate) const GESPRAECHE: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench\gespraeche";

/// Its parent, which exists in every world.
const OBEN: &str = r"C:\heim\beispiel\AppData\Local\agent-workbench";

/// A key of a harness session.
const KENNUNG: &str = "6f1c2e3a-4b5d-4e6f-8a7b-9c0d1e2f3a4b";

/// An entry of the stand-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Eintrag {
    /// A folder; opening it gives this answer (`Ok` for an own folder).
    Ordner(Result<(), Oeffnen>),
    /// A file with its bytes; `None`: opening or reading it is refused.
    Datei(Option<Vec<u8>>),
    /// A reparse point.
    Verweis,
}

/// The folder `gespraeche` and its parent in memory, by path, with the trace of the calls.
#[derive(Debug)]
pub(crate) struct Welt {
    /// The entries by path.
    pub(crate) eintraege: RefCell<BTreeMap<String, Eintrag>>,
    /// The calls, each with its path.
    pub(crate) spur: RefCell<Vec<String>>,
    /// Making an entry fails with [`Anlegen::Sonst`] for these paths.
    pub(crate) anlegen_scheitert: RefCell<Vec<String>>,
    /// Renaming fails with this answer before it looks at anything.
    pub(crate) umbenennen_scheitert: RefCell<Option<Umbenennen>>,
}

impl Welt {
    /// A world with the parent of `gespraeche` and without `gespraeche`.
    pub(crate) fn leer() -> Welt {
        Welt {
            eintraege: RefCell::new(BTreeMap::from([(OBEN.to_owned(), Eintrag::Ordner(Ok(())))])),
            spur: RefCell::default(),
            anlegen_scheitert: RefCell::default(),
            umbenennen_scheitert: RefCell::default(),
        }
    }

    /// A world with an own folder `gespraeche`.
    pub(crate) fn mit_basis() -> Welt {
        let w = Welt::leer();
        w.setzen(GESPRAECHE, Eintrag::Ordner(Ok(())));
        w
    }

    pub(crate) fn setzen(&self, pfad: &str, e: Eintrag) {
        self.eintraege.borrow_mut().insert(pfad.to_owned(), e);
    }

    pub(crate) fn eintrag(&self, pfad: &str) -> Option<Eintrag> {
        self.eintraege.borrow().get(pfad).cloned()
    }

    /// The conversation of the predecessor `alt` with the file `inhalt`.
    pub(crate) fn vorgaenger(&self, alt: &str, inhalt: &[u8]) {
        let o = format!(r"{GESPRAECHE}\{alt}");
        self.setzen(&o, Eintrag::Ordner(Ok(())));
        self.setzen(
            &format!(r"{o}\gespraech.json"),
            Eintrag::Datei(Some(inhalt.to_vec())),
        );
    }

    pub(crate) fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }

    fn ruf(&self, was: &str, pfad: &Path) -> String {
        let p = pfad.to_str().expect("text").to_owned();
        self.spur.borrow_mut().push(format!("{was} {p}"));
        p
    }

    fn neu(&self, pfad: &Path, e: Eintrag) -> Result<(), Anlegen> {
        let p = self.ruf("neu", pfad);
        if self.eintraege.borrow().contains_key(&p) {
            return Err(Anlegen::Besteht);
        }
        let eltern_da = p
            .rsplit_once('\\')
            .is_some_and(|(e, _)| self.eintrag(e) == Some(Eintrag::Ordner(Ok(()))));
        if !eltern_da || self.anlegen_scheitert.borrow().contains(&p) {
            return Err(Anlegen::Sonst);
        }
        self.setzen(&p, e);
        Ok(())
    }
}

impl GespraechSystem for Welt {
    type GespraechOrdner = String;

    fn gespraech_ordner(&self, pfad: &Path) -> Result<String, Oeffnen> {
        let p = self.ruf("ordner", pfad);
        match self.eintrag(&p) {
            None => Err(Oeffnen::Fehlt),
            Some(Eintrag::Ordner(r)) => r.map(|()| p),
            Some(Eintrag::Datei(_)) => Err(Oeffnen::Art),
            Some(Eintrag::Verweis) => Err(Oeffnen::Umgelenkt),
        }
    }

    fn gespraech_datei(&self, pfad: &Path) -> Option<Vec<u8>> {
        let p = self.ruf("datei", pfad);
        match self.eintrag(&p) {
            Some(Eintrag::Datei(Some(mut b))) => {
                b.truncate(usize::try_from(DATEI_MAX).expect("size") + 1);
                Some(b)
            }
            _ => None,
        }
    }

    fn gespraech_frei(&self, pfad: &Path) -> bool {
        let p = self.ruf("frei", pfad);
        self.eintrag(&p).is_none()
    }

    fn gespraech_ordner_neu(&self, pfad: &Path) -> Result<(), Anlegen> {
        self.neu(pfad, Eintrag::Ordner(Ok(())))
    }

    fn gespraech_datei_neu(&self, pfad: &Path, inhalt: &[u8]) -> Result<(), Anlegen> {
        self.neu(pfad, Eintrag::Datei(Some(inhalt.to_vec())))
    }

    fn gespraech_umbenennen(
        &self,
        ordner: &String,
        alt: &Path,
        neu: &str,
    ) -> Result<(), Umbenennen> {
        let a = self.ruf("umbenennen", alt);
        self.spur.borrow_mut().push(format!("nach {neu}"));
        if let Some(u) = *self.umbenennen_scheitert.borrow() {
            return Err(u);
        }
        assert_eq!(
            a.rsplit_once('\\').map(|(e, _)| e),
            Some(ordner.as_str()),
            "directly in the held folder"
        );
        let ziel = format!(r"{ordner}\{neu}");
        if self.eintrag(&a).is_none() {
            return Err(Umbenennen::Fehlt);
        }
        if self.eintrag(&ziel).is_some() {
            return Err(Umbenennen::Besteht);
        }
        let mut m = self.eintraege.borrow_mut();
        let alt_unter = format!(r"{a}\");
        let wandern: Vec<String> = m
            .keys()
            .filter(|k| **k == a || k.starts_with(&alt_unter))
            .cloned()
            .collect();
        for k in wandern {
            let e = m.remove(&k).expect("entry");
            m.insert(format!("{ziel}{}", &k[a.len()..]), e);
        }
        Ok(())
    }
}

/// A start file of version 2 under Windows: session `s-4`, `fortsetzung_von` as JSON text, harness `pi`.
fn start(fortsetzung_von: &str) -> Startdatei {
    start_mit(fortsetzung_von, r#""k-beispiel""#, 2)
}

fn start_mit(fortsetzung_von: &str, kunde: &str, fassung: u8) -> Startdatei {
    let text = if fassung == 2 {
        format!(
            r#"{{"fassung":2,"sitzung":"s-4","fortsetzung_von":{fortsetzung_von},"harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":{kunde},"arbeitsordner":"C:\\heim\\beispiel\\arbeit","effort":null,"name":null}}"#
        )
    } else {
        format!(
            r#"{{"fassung":1,"sitzung":"s-4","harness":"pi","modell":"qwen3:8b","route":"lokal-beispiel","kunde":{kunde},"arbeitsordner":"C:\\heim\\beispiel\\arbeit"}}"#
        )
    };
    start::lesen_datei_nach(text.as_bytes(), start::Pfadform::Windows).expect("start file")
}

/// `gespraech.json` of the predecessor that fits [`start`], with the key `kennung` (JSON text).
fn passend(kennung: &str) -> Vec<u8> {
    format!(
        r#"{{"fassung":1,"harness":"pi","arbeitsordner":"C:\\heim\\beispiel\\arbeit","route":"lokal-beispiel","kunde":"k-beispiel","kennung":{kennung}}}"#
    )
    .into_bytes()
}

fn pruefen_mit(w: &Welt, s: &Startdatei, fortsetzbar: bool) -> Result<Option<Fortsetzung>, Fehler> {
    pruefen(
        w,
        &Eingabe {
            gespraeche: Path::new(GESPRAECHE),
            start: s,
            fortsetzbar,
        },
    )
}

fn unter_g(name: &str) -> String {
    format!(r"{GESPRAECHE}\{name}")
}

/// A good continuation passes 5d with the old key and the key of `gespraech.json`, and opens `gespraeche`, the old folder and
/// its file in this order, then looks at the new name.
#[test]
fn a_good_continuation_passes_step_5d_with_its_key() {
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
    let f = pruefen_mit(&w, &start(r#""s-3""#), true);
    assert_eq!(
        f,
        Ok(Some(Fortsetzung {
            alt: "s-3".to_owned(),
            kennung: KENNUNG.to_owned()
        }))
    );
    assert_eq!(
        w.spur(),
        [
            format!("ordner {GESPRAECHE}"),
            format!("ordner {}", unter_g("s-3")),
            format!(r"datei {}\gespraech.json", unter_g("s-3")),
            format!("frei {}", unter_g("s-4")),
        ]
    );
}

/// 5d.1: without a harness that can continue the start ends with 69 before any call.
#[test]
fn step_5d_1_ends_before_any_call() {
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
    let f = pruefen_mit(&w, &start(r#""s-3""#), false);
    assert_eq!(f, Err(Fehler::FortsetzungUnmoeglich));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((69, "lauf.fortsetzung_unmoeglich"))
    );
    assert_eq!(w.spur(), Vec::<String>::new());
}

/// Under Windows no harness can continue yet, so 5d.1 refuses every harness.
#[test]
fn no_harness_continues_under_windows_yet() {
    for h in ["claude", "copilot", "pi", "opencode", ""] {
        assert!(!fortsetzbar(h), "{h}");
    }
}

/// 5d.2 and 5d.3 at the folders: a missing `gespraeche` or a missing old folder is 66; every other refusal (reparse point,
/// foreign, open list, no folder, an error of the system) is 65, at `gespraeche` and at the old folder.
#[test]
fn every_refusal_of_a_folder_has_its_code() {
    let w = Welt::leer();
    w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
    assert_eq!(
        pruefen_mit(&w, &start(r#""s-3""#), true),
        Err(Fehler::FortsetzungFehlt)
    );
    let w = Welt::mit_basis();
    let f = pruefen_mit(&w, &start(r#""s-3""#), true);
    assert_eq!(f, Err(Fehler::FortsetzungFehlt));
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((66, "lauf.fortsetzung_fehlt"))
    );
    let schlecht = [
        Eintrag::Verweis,
        Eintrag::Datei(None),
        Eintrag::Ordner(Err(Oeffnen::Fremd)),
        Eintrag::Ordner(Err(Oeffnen::Offen)),
        Eintrag::Ordner(Err(Oeffnen::Umgelenkt)),
        Eintrag::Ordner(Err(Oeffnen::Os)),
        Eintrag::Ordner(Err(Oeffnen::Volume)),
    ];
    for e in schlecht {
        for stelle in [GESPRAECHE.to_owned(), unter_g("s-3")] {
            let w = Welt::mit_basis();
            w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
            w.setzen(&stelle, e.clone());
            let f = pruefen_mit(&w, &start(r#""s-3""#), true);
            assert_eq!(f, Err(Fehler::FortsetzungKaputt), "{stelle} {e:?}");
            assert_eq!(
                f.map_err(|f| (f.exitcode(), f.code())),
                Err((65, "lauf.fortsetzung_kaputt"))
            );
        }
    }
}

/// 5d.3 at the file: missing, refused, over 4096 bytes, without `route` or `kunde`, another `fassung`, an unknown key, a key out
/// of form: 65. Exactly 4096 bytes pass.
#[test]
fn every_fault_of_the_file_is_kaputt_and_4096_bytes_pass() {
    let datei = format!(r"{}\gespraech.json", unter_g("s-3"));
    let gut = passend(&format!("\"{KENNUNG}\""));
    let mut grenze = gut.clone();
    grenze.resize(usize::try_from(DATEI_MAX).expect("size"), b' ');
    let mut zu_lang = grenze.clone();
    zu_lang.push(b' ');
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &grenze);
    assert!(matches!(
        pruefen_mit(&w, &start(r#""s-3""#), true),
        Ok(Some(_))
    ));
    let ohne_route = br#"{"fassung":1,"harness":"pi","arbeitsordner":"C:\\heim\\beispiel\\arbeit","kunde":"k-beispiel","kennung":null}"#;
    let fassung_2 = String::from_utf8(gut.clone())
        .expect("text")
        .replace(r#""fassung":1"#, r#""fassung":2"#);
    let mehr = String::from_utf8(gut.clone())
        .expect("text")
        .replace(r#"{"fassung""#, r#"{"x":1,"fassung""#);
    let kennung_gross = String::from_utf8(gut.clone())
        .expect("text")
        .replace(KENNUNG, &KENNUNG.to_uppercase());
    for e in [
        None,
        Some(Eintrag::Datei(None)),
        Some(Eintrag::Verweis),
        Some(Eintrag::Ordner(Ok(()))),
        Some(Eintrag::Datei(Some(zu_lang))),
        Some(Eintrag::Datei(Some(ohne_route.to_vec()))),
        Some(Eintrag::Datei(Some(fassung_2.into_bytes()))),
        Some(Eintrag::Datei(Some(mehr.into_bytes()))),
        Some(Eintrag::Datei(Some(kennung_gross.into_bytes()))),
        Some(Eintrag::Datei(Some(b"{}".to_vec()))),
    ] {
        let w = Welt::mit_basis();
        w.vorgaenger("s-3", &gut);
        match &e {
            None => {
                w.eintraege.borrow_mut().remove(&datei);
            }
            Some(x) => w.setzen(&datei, x.clone()),
        }
        assert_eq!(
            pruefen_mit(&w, &start(r#""s-3""#), true),
            Err(Fehler::FortsetzungKaputt),
            "{e:?}"
        );
    }
}

/// 5d.3a: a predecessor of version 1 (`kennung` `null`) is 69, also when it is foreign and the new name is taken (5d.3a comes
/// before 5d.4 and 5d.5).
#[test]
fn step_5d_3a_ends_a_predecessor_without_key_with_69_before_5d_4() {
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &passend("null"));
    let f = pruefen_mit(&w, &start(r#""s-3""#), true);
    assert_eq!(f, Err(Fehler::FortsetzungUnmoeglich));
    let fremd = String::from_utf8(passend("null"))
        .expect("text")
        .replace(r#""pi""#, r#""opencode""#);
    w.vorgaenger("s-3", fremd.as_bytes());
    w.setzen(&unter_g("s-4"), Eintrag::Ordner(Ok(())));
    assert_eq!(
        pruefen_mit(&w, &start(r#""s-3""#), true),
        Err(Fehler::FortsetzungUnmoeglich)
    );
}

/// 5d.4: harness, working folder, route and customer each exactly equal, `null` only equal to `null`: else 65
/// `lauf.fortsetzung_fremd`, before 5d.5.
#[test]
fn step_5d_4_refuses_every_other_field_with_65_before_5d_5() {
    let gut = String::from_utf8(passend(&format!("\"{KENNUNG}\""))).expect("text");
    for (alt, neu) in [
        (r#""harness":"pi""#, r#""harness":"opencode""#),
        (r#""route":"lokal-beispiel""#, r#""route":"lokal-anders""#),
        (r#""kunde":"k-beispiel""#, r#""kunde":"k-anders""#),
        (r#""kunde":"k-beispiel""#, r#""kunde":null"#),
        ("arbeit\"", "Arbeit\""),
        ("arbeit\"", "arbeit\\\\x\""),
    ] {
        assert!(gut.contains(alt), "{alt}");
        let w = Welt::mit_basis();
        w.vorgaenger("s-3", gut.replacen(alt, neu, 1).as_bytes());
        w.setzen(&unter_g("s-4"), Eintrag::Verweis);
        let f = pruefen_mit(&w, &start(r#""s-3""#), true);
        assert_eq!(f, Err(Fehler::FortsetzungFremd), "{neu}");
        assert_eq!(
            f.map_err(|f| (f.exitcode(), f.code())),
            Err((65, "lauf.fortsetzung_fremd"))
        );
    }
    // a start without a customer against a conversation with one
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", gut.as_bytes());
    assert_eq!(
        pruefen_mit(&w, &start_mit(r#""s-3""#, "null", 2), true),
        Err(Fehler::FortsetzungFremd)
    );
}

/// 5d.5: any entry at the new name (folder, file, reparse point) is 73.
#[test]
fn step_5d_5_refuses_a_taken_name_with_73() {
    for e in [
        Eintrag::Ordner(Ok(())),
        Eintrag::Datei(Some(Vec::new())),
        Eintrag::Verweis,
    ] {
        let w = Welt::mit_basis();
        w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
        w.setzen(&unter_g("s-4"), e.clone());
        let f = pruefen_mit(&w, &start(r#""s-3""#), true);
        assert_eq!(f, Err(Fehler::SitzungBelegt), "{e:?}");
        assert_eq!(
            f.map_err(|f| (f.exitcode(), f.code())),
            Err((73, "lauf.sitzung_belegt"))
        );
    }
}

/// 5d.6: a new start with a usable `gespraeche` ends with 73 when any entry `<sitzung>` is there; without `gespraeche` or with
/// one that is not usable it checks nothing.
#[test]
fn step_5d_6_checks_a_new_start_only_with_a_usable_folder() {
    let neu = start("null");
    let w = Welt::mit_basis();
    assert_eq!(pruefen_mit(&w, &neu, false), Ok(None));
    assert_eq!(
        w.spur(),
        [
            format!("ordner {GESPRAECHE}"),
            format!("frei {}", unter_g("s-4"))
        ]
    );
    for e in [
        Eintrag::Ordner(Ok(())),
        Eintrag::Datei(None),
        Eintrag::Verweis,
    ] {
        let w = Welt::mit_basis();
        w.setzen(&unter_g("s-4"), e.clone());
        assert_eq!(
            pruefen_mit(&w, &neu, false),
            Err(Fehler::SitzungBelegt),
            "{e:?}"
        );
    }
    for basis in [
        None,
        Some(Eintrag::Verweis),
        Some(Eintrag::Ordner(Err(Oeffnen::Offen))),
    ] {
        let w = Welt::leer();
        if let Some(b) = basis.clone() {
            w.setzen(GESPRAECHE, b);
        }
        w.setzen(&unter_g("s-4"), Eintrag::Ordner(Ok(())));
        assert_eq!(pruefen_mit(&w, &neu, true), Ok(None), "{basis:?}");
        assert_eq!(w.spur(), [format!("ordner {GESPRAECHE}")]);
    }
    // version 1 is a new start too
    let w = Welt::mit_basis();
    w.setzen(&unter_g("s-4"), Eintrag::Ordner(Ok(())));
    assert_eq!(
        pruefen_mit(&w, &start_mit("", "null", 1), false),
        Err(Fehler::SitzungBelegt)
    );
}

/// Step 8, new start of version 2: `gespraeche` is made when it is missing, then the folder of the session, `gespraech.json`
/// with the values of the start file and `kennung` `null`, and the empty folder `zustand`, in this order.
#[test]
fn step_8_makes_the_conversation_of_a_new_start() {
    let w = Welt::leer();
    let s = start("null");
    assert_eq!(bereitstellen(&w, Path::new(GESPRAECHE), &s, None), Ok(None));
    let o = unter_g("s-4");
    assert_eq!(
        w.spur(),
        [
            format!("ordner {GESPRAECHE}"),
            format!("neu {GESPRAECHE}"),
            format!("ordner {GESPRAECHE}"),
            format!("neu {o}"),
            format!(r"neu {o}\gespraech.json"),
            format!(r"neu {o}\zustand"),
        ]
    );
    let soll = br#"{"fassung":1,"harness":"pi","arbeitsordner":"C:\\heim\\beispiel\\arbeit","route":"lokal-beispiel","kunde":"k-beispiel","kennung":null}
"#;
    assert_eq!(
        w.eintrag(&format!(r"{o}\gespraech.json")),
        Some(Eintrag::Datei(Some(soll.to_vec())))
    );
    assert_eq!(
        w.eintrag(&format!(r"{o}\zustand")),
        Some(Eintrag::Ordner(Ok(())))
    );
    // version 1: no folder `zustand`, `kunde` `null` as in the start file
    let w = Welt::mit_basis();
    assert_eq!(
        bereitstellen(&w, Path::new(GESPRAECHE), &start_mit("", "null", 1), None),
        Ok(None)
    );
    assert_eq!(w.eintrag(&format!(r"{o}\zustand")), None);
    let text = match w.eintrag(&format!(r"{o}\gespraech.json")) {
        Some(Eintrag::Datei(Some(b))) => String::from_utf8(b).expect("text"),
        x => panic!("{x:?}"),
    };
    assert!(text.contains(r#""kunde":null,"kennung":null}"#), "{text}");
}

/// Step 8 refuses: an entry at the new name is 73; a `gespraeche` that cannot be used, a missing parent and every fault of
/// making the file or `zustand` are 70.
#[test]
fn every_fault_of_step_8_has_its_code() {
    let s = start("null");
    let o = unter_g("s-4");
    let w = Welt::mit_basis();
    w.setzen(&o, Eintrag::Verweis);
    let f = bereitstellen(&w, Path::new(GESPRAECHE), &s, None);
    assert_eq!(f, Err(Fehler::SitzungBelegt));
    for b in [
        Eintrag::Verweis,
        Eintrag::Ordner(Err(Oeffnen::Offen)),
        Eintrag::Datei(None),
    ] {
        let w = Welt::leer();
        w.setzen(GESPRAECHE, b.clone());
        assert_eq!(
            bereitstellen(&w, Path::new(GESPRAECHE), &s, None),
            Err(Fehler::Intern),
            "{b:?}"
        );
        assert_eq!(w.eintrag(&o), None);
    }
    let w = Welt::leer();
    w.eintraege.borrow_mut().clear();
    let f = bereitstellen(&w, Path::new(GESPRAECHE), &s, None);
    assert_eq!(
        f.map_err(|f| (f.exitcode(), f.code())),
        Err((70, "lauf.intern"))
    );
    for scheitert in [
        o.clone(),
        format!(r"{o}\gespraech.json"),
        format!(r"{o}\zustand"),
    ] {
        let w = Welt::mit_basis();
        w.anlegen_scheitert.borrow_mut().push(scheitert.clone());
        assert_eq!(
            bereitstellen(&w, Path::new(GESPRAECHE), &s, None),
            Err(Fehler::Intern),
            "{scheitert}"
        );
    }
}

/// Step 8, continuing: the old folder moves to the new session with its content; [`zurueck`] moves it back. The second
/// renaming of the same old key finds nothing (66); a taken new name is 73 and nothing moves; every other fault is 70.
#[test]
fn continuing_renames_without_replacing_and_back() {
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
    let s = start(r#""s-3""#);
    let f = Fortsetzung {
        alt: "s-3".to_owned(),
        kennung: KENNUNG.to_owned(),
    };
    assert_eq!(
        bereitstellen(&w, Path::new(GESPRAECHE), &s, Some(&f)),
        Ok(Some("s-3".to_owned()))
    );
    assert_eq!(
        w.spur(),
        [
            format!("ordner {GESPRAECHE}"),
            format!("umbenennen {}", unter_g("s-3")),
            "nach s-4".to_owned()
        ]
    );
    assert_eq!(w.eintrag(&unter_g("s-3")), None);
    assert!(
        w.eintrag(&format!(r"{}\gespraech.json", unter_g("s-4")))
            .is_some()
    );
    let zweit = bereitstellen(&w, Path::new(GESPRAECHE), &s, Some(&f));
    assert_eq!(
        zweit.map_err(|f| (f.exitcode(), f.code())),
        Err((66, "lauf.fortsetzung_fehlt"))
    );
    zurueck(&w, Path::new(GESPRAECHE), "s-4", "s-3");
    assert!(
        w.eintrag(&format!(r"{}\gespraech.json", unter_g("s-3")))
            .is_some()
    );
    assert_eq!(w.eintrag(&unter_g("s-4")), None);
    // a taken new name: nothing moves
    w.setzen(&unter_g("s-4"), Eintrag::Datei(Some(b"x".to_vec())));
    assert_eq!(
        bereitstellen(&w, Path::new(GESPRAECHE), &s, Some(&f)),
        Err(Fehler::SitzungBelegt)
    );
    assert!(w.eintrag(&unter_g("s-3")).is_some());
    assert_eq!(
        w.eintrag(&unter_g("s-4")),
        Some(Eintrag::Datei(Some(b"x".to_vec())))
    );
    // going back never replaces either
    zurueck(&w, Path::new(GESPRAECHE), "s-3", "s-4");
    assert_eq!(
        w.eintrag(&unter_g("s-4")),
        Some(Eintrag::Datei(Some(b"x".to_vec())))
    );
    // every other fault, and a `gespraeche` that cannot be opened
    let w = Welt::mit_basis();
    w.vorgaenger("s-3", &passend(&format!("\"{KENNUNG}\"")));
    *w.umbenennen_scheitert.borrow_mut() = Some(Umbenennen::Sonst);
    assert_eq!(
        bereitstellen(&w, Path::new(GESPRAECHE), &s, Some(&f)),
        Err(Fehler::Intern)
    );
    let w = Welt::leer();
    assert_eq!(
        bereitstellen(&w, Path::new(GESPRAECHE), &s, Some(&f)),
        Err(Fehler::Intern)
    );
    zurueck(&w, Path::new(GESPRAECHE), "s-4", "s-3");
    assert_eq!(
        w.spur().last().map(String::as_str),
        Some(format!("ordner {GESPRAECHE}").as_str())
    );
}

/// An entry below a folder is formed by the rule of Windows on every system.
#[test]
fn an_entry_below_is_joined_with_a_backslash() {
    assert_eq!(
        unter(Path::new(GESPRAECHE), "s-1"),
        Some(PathBuf::from(unter_g("s-1")))
    );
}
