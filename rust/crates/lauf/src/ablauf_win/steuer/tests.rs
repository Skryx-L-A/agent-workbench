//! Steps 6c and 6d against a stand-in: the order of the calls, the request line, every refusal with 69 and the forms of the
//! answer, the SID and the name.

use std::cell::RefCell;
use std::rc::Rc;

use super::{
    Projekt, SteuerSystem, Steuerweg, appcontainer_sid_form, name_form, projekt_neu_zeile,
    schritte_6c_6d, sid_aus_antwort,
};
use crate::fehler::Fehler;

const SCHLUESSEL: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SID: &str = "S-1-15-2-1-2-3-4-5-6-4294967295";
const NAME: &str = "wb.0123456789abcdef0123456789abcdef";

type Spur = Rc<RefCell<Vec<String>>>;

struct Weg {
    spur: Spur,
    antwort: Option<Vec<u8>>,
}

impl Steuerweg for Weg {
    fn anfrage(&mut self, zeile: &[u8]) -> Option<Vec<u8>> {
        self.spur
            .borrow_mut()
            .push(format!("anfrage {}", String::from_utf8_lossy(zeile)));
        self.antwort.clone()
    }
}

struct Attrappe {
    spur: Spur,
    dienst: bool,
    antwort: Option<Vec<u8>>,
    profil: Option<Projekt>,
}

impl Attrappe {
    fn neu() -> Self {
        Attrappe {
            spur: Spur::default(),
            dienst: true,
            antwort: Some(format!(r#"{{"ok":true,"sid":"{SID}"}}"#).into_bytes()),
            profil: Some(Projekt {
                name: NAME.to_owned(),
                sid: SID.to_owned(),
            }),
        }
    }

    fn spur(&self) -> Vec<String> {
        self.spur.borrow().clone()
    }
}

impl SteuerSystem for Attrappe {
    type Steuer = Weg;

    fn steuer_oeffnen(&self) -> Option<Weg> {
        self.spur.borrow_mut().push("dienst".to_owned());
        self.dienst.then(|| Weg {
            spur: Rc::clone(&self.spur),
            antwort: self.antwort.clone(),
        })
    }

    fn profil(&self, schluessel: &str) -> Option<Projekt> {
        self.spur.borrow_mut().push(format!("profil {schluessel}"));
        self.profil.clone()
    }
}

#[test]
fn the_steps_run_in_the_order_of_the_contract_and_give_the_project() {
    let s = Attrappe::neu();
    let (_, projekt) = schritte_6c_6d(&s, SCHLUESSEL).expect("6c and 6d");
    assert_eq!(
        projekt,
        Projekt {
            name: NAME.to_owned(),
            sid: SID.to_owned()
        }
    );
    assert_eq!(
        s.spur(),
        vec![
            "dienst".to_owned(),
            format!(r#"anfrage {{"op":"projekt_neu","ordner":"{SCHLUESSEL}"}}"#),
            format!("profil {SCHLUESSEL}"),
        ]
    );
}

#[test]
fn the_request_is_exactly_the_line_of_the_contract() {
    assert_eq!(
        projekt_neu_zeile(SCHLUESSEL),
        format!(r#"{{"op":"projekt_neu","ordner":"{SCHLUESSEL}"}}"#)
    );
}

#[test]
fn without_the_account_of_the_service_nothing_is_sent() {
    let mut s = Attrappe::neu();
    s.dienst = false;
    assert_eq!(
        schritte_6c_6d(&s, SCHLUESSEL).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert_eq!(s.spur(), vec!["dienst".to_owned()]);
}

#[test]
fn without_an_answer_no_profile_is_made() {
    let mut s = Attrappe::neu();
    s.antwort = None;
    assert_eq!(
        schritte_6c_6d(&s, SCHLUESSEL).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert_eq!(s.spur().len(), 2, "{:?}", s.spur());
}

#[test]
fn every_answer_out_of_form_ends_with_69_before_the_profile() {
    for antwort in [
        r#"{"ok":false,"code":"dienst.projekt_unbekannt"}"#.to_owned(),
        r#"{"ok":true}"#.to_owned(),
        format!(r#"{{"ok":true,"sid":"{SID}","mehr":1}}"#),
        format!(r#"{{"ok":"true","sid":"{SID}"}}"#),
        format!(r#"{{"ok":1,"sid":"{SID}"}}"#),
        format!(r#"{{"ok":false,"sid":"{SID}"}}"#),
        r#"{"ok":true,"sid":7}"#.to_owned(),
        r#"{"ok":true,"sid":"S-1-5-21-1-2-3-1001"}"#.to_owned(),
        format!(r#"{{"sid":"{SID}","x":true}}"#),
        format!(r#"[true,"{SID}"]"#),
        "kein json".to_owned(),
        String::new(),
    ] {
        let mut s = Attrappe::neu();
        s.antwort = Some(antwort.clone().into_bytes());
        assert_eq!(
            schritte_6c_6d(&s, SCHLUESSEL).err(),
            Some(Fehler::EinschlussFehlt),
            "{antwort}"
        );
        assert_eq!(s.spur().len(), 2, "{antwort}: {:?}", s.spur());
    }
}

#[test]
fn the_order_of_the_fields_of_the_answer_does_not_matter() {
    let mut s = Attrappe::neu();
    s.antwort = Some(format!(r#"{{"sid":"{SID}","ok":true}}"#).into_bytes());
    assert!(schritte_6c_6d(&s, SCHLUESSEL).is_ok());
}

#[test]
fn without_a_profile_the_start_ends_with_69() {
    let mut s = Attrappe::neu();
    s.profil = None;
    assert_eq!(
        schritte_6c_6d(&s, SCHLUESSEL).err(),
        Some(Fehler::EinschlussFehlt)
    );
    assert_eq!(s.spur().len(), 3);
}

#[test]
fn a_profile_with_another_sid_than_the_service_ends_with_69() {
    let mut s = Attrappe::neu();
    s.profil = Some(Projekt {
        name: NAME.to_owned(),
        sid: "S-1-15-2-1-2-3-4-5-6-7".to_owned(),
    });
    assert_eq!(
        schritte_6c_6d(&s, SCHLUESSEL).err(),
        Some(Fehler::EinschlussFehlt)
    );
}

#[test]
fn a_profile_with_a_name_out_of_form_ends_with_69() {
    for name in [
        "wb.0123456789ABCDEF0123456789abcdef",
        "wb.0123456789abcdef0123456789abcde",
        "wb.0123456789abcdef0123456789abcdef0",
        "xb.0123456789abcdef0123456789abcdef",
        "",
    ] {
        let mut s = Attrappe::neu();
        s.profil = Some(Projekt {
            name: name.to_owned(),
            sid: SID.to_owned(),
        });
        assert_eq!(
            schritte_6c_6d(&s, SCHLUESSEL).err(),
            Some(Fehler::EinschlussFehlt),
            "{name}"
        );
    }
}

#[test]
fn a_key_out_of_form_reaches_neither_the_service_nor_the_profile() {
    for schluessel in [
        "",
        &SCHLUESSEL[1..],
        &format!("{SCHLUESSEL}0"),
        &SCHLUESSEL.replace('a', "A"),
        &SCHLUESSEL.replace('a', "g"),
    ] {
        let s = Attrappe::neu();
        assert_eq!(
            schritte_6c_6d(&s, schluessel).err(),
            Some(Fehler::EinschlussFehlt),
            "{schluessel}"
        );
        assert!(s.spur().is_empty(), "{schluessel}");
    }
}

#[test]
fn the_form_of_an_app_container_sid() {
    assert!(appcontainer_sid_form(SID));
    assert!(appcontainer_sid_form("S-1-15-2-0-0-0-0-0-0-0"));
    for falsch in [
        "S-1-15-2-1-2-3-4-5-6",
        "S-1-15-2-1-2-3-4-5-6-7-8",
        "S-1-15-2-1-2-3-4-5-6-4294967296",
        "S-1-15-2-1-2-3-4-5-6-07",
        "S-1-15-2-1-2-3-4-5-6-+7",
        "S-1-15-2-1-2-3-4-5-6-",
        "S-1-15-3-1-2-3-4-5-6-7",
        "s-1-15-2-1-2-3-4-5-6-7",
        "S-1-15-2-1-2-3-4-5-6-7 ",
        "S-1-15-2-1-2-3-4-5--7",
        "S-1-15-2-",
        "",
    ] {
        assert!(!appcontainer_sid_form(falsch), "{falsch}");
    }
}

#[test]
fn the_sid_of_an_answer() {
    assert_eq!(
        sid_aus_antwort(format!(r#"{{"ok":true,"sid":"{SID}"}}"#).as_bytes()),
        Some(SID.to_owned())
    );
    assert_eq!(sid_aus_antwort(br#"{"ok":true,"sid":"S-1-15-2-1"}"#), None);
}

#[test]
fn the_form_of_a_name() {
    assert!(name_form(NAME));
    assert!(!name_form("wb."));
    assert!(!name_form(&format!("{NAME}0")));
    assert!(!name_form(&NAME.replace('a', "g")));
}

/// Every refusal of steps 6c and 6d names its step on standard error (decision of the orchestrator, 11.12.2026): no account of
/// the service, a key out of form or no answer over the pipe (the service does not run) `6c.steuer`, an answer out of form
/// `6d.projekt`, no profile or another SID
/// `6d.profil`. The line holds neither the key nor a SID.
#[test]
fn every_refusal_of_6c_and_6d_names_its_step() {
    let ohne_dienst = Attrappe {
        dienst: false,
        ..Attrappe::neu()
    };
    let ohne_antwort = Attrappe {
        antwort: None,
        ..Attrappe::neu()
    };
    let falsche_antwort = Attrappe {
        antwort: Some(br#"{"ok":true}"#.to_vec()),
        ..Attrappe::neu()
    };
    let ohne_profil = Attrappe {
        profil: None,
        ..Attrappe::neu()
    };
    let andere_sid = Attrappe {
        profil: Some(Projekt {
            name: NAME.to_owned(),
            sid: "S-1-15-2-1-2-3-4-5-6-7".to_owned(),
        }),
        ..Attrappe::neu()
    };
    for (s, schluessel, schritt) in [
        (&ohne_dienst, SCHLUESSEL, "6c.steuer"),
        (&Attrappe::neu(), "kein-schluessel", "6c.steuer"),
        (&ohne_antwort, SCHLUESSEL, "6c.steuer"),
        (&falsche_antwort, SCHLUESSEL, "6d.projekt"),
        (&ohne_profil, SCHLUESSEL, "6d.profil"),
        (&andere_sid, SCHLUESSEL, "6d.profil"),
    ] {
        let zeile = schritte_6c_6d(s, schluessel)
            .err()
            .map(|f| f.zeile())
            .unwrap_or_default();
        assert_eq!(
            zeile,
            format!("lauf.einschluss_fehlt: Einschluss nicht verfuegbar (schritt={schritt})\n")
        );
        for geheim in [SCHLUESSEL, SID, NAME, "S-1-15"] {
            assert!(!zeile.contains(geheim), "{geheim} in {zeile:?}");
        }
    }
}
