//! Steps 7a and 7b, the start of a helper: the ready lines, the time limit, the codes, the arguments of the search process.

use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use super::{
    Ausfall, BEREIT_FRIST, Bereitform, HilfeSystem, Suche, bereit_lesen, starten, such_argumente,
    such_pipe, suche_starten,
};
use crate::fehler::Fehler;

const ZUFALL: &str = "0123456789abcdef0123456789abcdef";
const PAKET: &str = "S-1-15-2-1-2-3-4-5-6-7";

/// The stand-in: it records each start and answers with `antwort`.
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
        _eingabe: Option<&[u8]>,
        frist: Duration,
    ) -> Result<(&'static str, Vec<u8>), Ausfall> {
        self.starts
            .borrow_mut()
            .push((programm.display().to_string(), args.to_vec(), frist));
        self.umgebungen.borrow_mut().push(umgebung.to_vec());
        self.antwort.clone().map(|z| ("hilfe", z))
    }
    fn schein_zufall(&self) -> Option<[u8; crate::schein::ZUFALL_BYTES]> {
        self.zufall
    }
}

fn suche() -> Suche<'static> {
    Suche {
        programm: Path::new(r"C:\Programme\wb\bin\rangkern.exe"),
        vault: Path::new(r"C:\Daten\vault"),
        route: "lokal-beispiel",
        sitzung: "s1",
        einstellungen: Path::new(r"C:\Daten\einstellungen.json"),
        protokoll: Path::new(r"C:\Daten\protokoll"),
        paket_sid: PAKET,
    }
}

#[test]
fn the_two_forms_of_a_ready_line() {
    assert_eq!(
        bereit_lesen(br#"{"bereit":true}"#, Bereitform::Ohne),
        Some(None)
    );
    assert_eq!(
        bereit_lesen(br#"{"bereit":true,"port":41001}"#, Bereitform::MitPort),
        Some(Some(41001))
    );
    assert_eq!(
        bereit_lesen(br#"{"port":65535,"bereit":true}"#, Bereitform::MitPort),
        Some(Some(65535))
    );
    assert_eq!(
        bereit_lesen(br#"{"bereit":true,"port":1}"#, Bereitform::MitPort),
        Some(Some(1))
    );
}

#[test]
fn every_other_line_is_no_readiness() {
    for (zeile, form) in [
        (r#"{"bereit":true,"port":41001}"#, Bereitform::Ohne),
        (r#"{"bereit":true}"#, Bereitform::MitPort),
        (r#"{"bereit":false}"#, Bereitform::Ohne),
        (r#"{"bereit":"true"}"#, Bereitform::Ohne),
        (r#"{"bereit":true,"x":1}"#, Bereitform::Ohne),
        (r#"{"bereit":true,"port":0}"#, Bereitform::MitPort),
        (r#"{"bereit":true,"port":65536}"#, Bereitform::MitPort),
        (r#"{"bereit":true,"port":-1}"#, Bereitform::MitPort),
        (r#"{"bereit":true,"port":"41001"}"#, Bereitform::MitPort),
        (r#"{"bereit":true,"port":41001.5}"#, Bereitform::MitPort),
        (r#"{"bereit":true,"port":41001,"x":1}"#, Bereitform::MitPort),
        (r#"{"bereit":false,"port":41001}"#, Bereitform::MitPort),
        (r#"{"port":41001}"#, Bereitform::MitPort),
        ("[true]", Bereitform::Ohne),
        ("", Bereitform::Ohne),
        ("bereit", Bereitform::Ohne),
    ] {
        assert_eq!(
            bereit_lesen(zeile.as_bytes(), form),
            None,
            "{zeile} {form:?}"
        );
    }
}

#[test]
fn a_helper_starts_with_the_limit_of_the_contract() {
    let s = Attrappe::mit(r#"{"bereit":true,"port":41001}"#);
    let g = starten(
        &s,
        Path::new("p.exe"),
        &["a".to_owned()],
        &[("N".to_owned(), "w".to_owned())],
        None,
        Bereitform::MitPort,
    )
    .expect("ready");
    assert_eq!(g.port, Some(41001));
    assert_eq!(g.hilfe, "hilfe");
    assert_eq!(BEREIT_FRIST, Duration::from_secs(10));
    assert_eq!(
        s.starts.borrow().clone(),
        vec![(
            "p.exe".to_owned(),
            vec!["a".to_owned()],
            Duration::from_secs(10)
        )]
    );
    assert_eq!(
        s.umgebungen.borrow().clone(),
        [vec![("N".to_owned(), "w".to_owned())]]
    );
}

#[test]
fn a_line_out_of_form_and_a_failed_start_are_no_readiness() {
    let s = Attrappe::mit(r#"{"bereit":true}"#);
    assert_eq!(
        starten(&s, Path::new("p.exe"), &[], &[], None, Bereitform::MitPort).err(),
        Some(Ausfall::NichtBereit)
    );
    for a in [Ausfall::Fehlt, Ausfall::NichtBereit] {
        let s = Attrappe {
            starts: RefCell::default(),
            umgebungen: RefCell::default(),
            antwort: Err(a),
            zufall: None,
        };
        assert_eq!(
            starten(&s, Path::new("p.exe"), &[], &[], None, Bereitform::Ohne).err(),
            Some(a)
        );
    }
}

#[test]
fn the_first_line_ends_at_its_lf_and_has_a_limit() {
    use super::{ZEILE_MAX, erste_zeile};
    assert_eq!(
        erste_zeile(&b"{\"bereit\":true}\nrest"[..]),
        Some(b"{\"bereit\":true}".to_vec())
    );
    assert_eq!(erste_zeile(&b"\n"[..]), Some(Vec::new()));
    assert_eq!(erste_zeile(&b"ohne lf"[..]), None);
    assert_eq!(erste_zeile(&b""[..]), None);
    let genau = [vec![b'a'; ZEILE_MAX], b"\n".to_vec()].concat();
    assert_eq!(erste_zeile(&genau[..]), Some(vec![b'a'; ZEILE_MAX]));
    let zu_lang = [vec![b'a'; ZEILE_MAX + 1], b"\n".to_vec()].concat();
    assert_eq!(erste_zeile(&zu_lang[..]), None);
}

#[test]
fn the_name_of_the_search_pipe() {
    assert_eq!(
        such_pipe(ZUFALL).as_deref(),
        Some(r"\\.\pipe\wb-such-0123456789abcdef0123456789abcdef")
    );
    for falsch in [
        "",
        &ZUFALL[1..],
        &format!("{ZUFALL}0"),
        &ZUFALL.replace('a', "A"),
        &ZUFALL.replace('a', "g"),
        &ZUFALL.replace('a', "\\"),
    ] {
        assert_eq!(such_pipe(falsch), None, "{falsch}");
    }
}

#[test]
fn the_search_process_gets_the_pipe_and_the_sid_of_the_container() {
    let s = Attrappe::mit(r#"{"bereit":true}"#);
    let (hilfe, pipe) = suche_starten(&s, &suche(), Some(ZUFALL)).expect("7a");
    assert_eq!(hilfe, "hilfe");
    assert_eq!(pipe, format!(r"\\.\pipe\wb-such-{ZUFALL}"));
    let starts = s.starts.borrow().clone();
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0].0, r"C:\Programme\wb\bin\rangkern.exe");
    assert_eq!(starts[0].1, such_argumente(&suche(), &pipe));
    // the search process gets no ticket: only the model path checks it
    assert_eq!(s.umgebungen.borrow().clone(), [Vec::new()]);
    assert_eq!(
        starts[0].1,
        [
            "sitzung",
            r"C:\Daten\vault",
            "--socket",
            &pipe,
            "--route",
            "lokal-beispiel",
            "--sitzung",
            "s1",
            "--einstellungen",
            r"C:\Daten\einstellungen.json",
            "--protokoll",
            r"C:\Daten\protokoll",
            "--paket-sid",
            PAKET,
        ]
        .map(str::to_owned)
        .to_vec()
    );
    assert!(!starts[0].1.iter().any(|a| a == "--socket-rechte"));
}

#[test]
fn the_codes_of_step_7a() {
    // no randomness: nothing starts
    let s = Attrappe::mit(r#"{"bereit":true}"#);
    assert_eq!(
        suche_starten(&s, &suche(), None).err(),
        Some(Fehler::SucheFehlt)
    );
    assert_eq!(
        suche_starten(&s, &suche(), Some("kurz")).err(),
        Some(Fehler::SucheFehlt)
    );
    assert!(s.starts.borrow().is_empty());
    let s = Attrappe {
        starts: RefCell::default(),
        umgebungen: RefCell::default(),
        zufall: None,
        antwort: Err(Ausfall::Fehlt),
    };
    assert_eq!(
        suche_starten(&s, &suche(), Some(ZUFALL)).err(),
        Some(Fehler::SucheFehlt)
    );
    for antwort in [
        Err(Ausfall::NichtBereit),
        Ok(br#"{"bereit":true,"port":1}"#.to_vec()),
    ] {
        let s = Attrappe {
            starts: RefCell::default(),
            umgebungen: RefCell::default(),
            zufall: None,
            antwort,
        };
        assert_eq!(
            suche_starten(&s, &suche(), Some(ZUFALL)).err(),
            Some(Fehler::SucheNichtBereit)
        );
    }
    assert_eq!(Fehler::SucheFehlt.exitcode(), 69);
    assert_eq!(Fehler::SucheNichtBereit.exitcode(), 69);
}
