use super::*;
use crate::wb::laufdateien::{self, Ca, Werte};
use crate::wb::probe::{HARNESS, INSTALLATION};
use std::cell::RefCell;
use std::collections::BTreeMap;
use winsys::Sid;

const PERSON: &str = "S-1-5-21-1-2-3-1001";
const ORDNER: &str = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001";
const VORGABE: &str = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001\\vorgabe.json";
const LAUF: &str = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001\\lauf.json";
const SCHLUESSEL: &str = "C:\\Users\\beispiel\\schluessel-lokal.txt";

/// The check values of the guide for the team tests (package contract, part "wb vorgabe", case SL1): `lauf.json` as
/// `wb laufordner anlegen` writes it from the template with the values of the tests, before and after the call.
const ALT_PRUEFWERT: &str = "5095afa6f947f0911b6af79123ba83b6723929e1c96e29940aee31a810d99bc6";
const PRUEFWERT: &str = "abec9f72ab79aaf65422b5785860ffbcfc098d06c4f0fdf4aefc1c898ec7f020";

/// A file of the package below `rust/paket/windows-x64`.
fn paketdatei(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../paket/windows-x64")
            .join(name),
    )
    .expect(name)
}

/// `lauf.json` as `wb laufordner anlegen` makes it from the template of the package: the values of the tests of `laufdateien`,
/// the harness of the tests, `ca_zulassung` `offen`.
fn lauf_alt() -> String {
    let werte = Werte {
        installation: INSTALLATION.to_owned(),
        daten: "C:\\Users\\beispiel\\AppData\\Local\\agent-workbench".to_owned(),
        protokoll: "C:\\ProgramData\\agent-workbench\\protokoll\\S-1-5-21-1-2-3-1001".to_owned(),
        windows: "C:\\Windows".to_owned(),
    };
    let v = laufdateien::lauf_vorlage(paketdatei("lauf-vorlage.json").as_bytes(), &werte)
        .expect("template");
    let harness =
        laufdateien::harness_datei(crate::wb::probe::HARNESS_DATEI.as_bytes(), INSTALLATION)
            .expect("harness");
    let mut ordner = laufdateien::programmordner(INSTALLATION);
    ordner.push(HARNESS.to_owned());
    String::from_utf8(laufdateien::lauf_json(&v, Ca::Offen, &harness, &ordner).expect("bytes"))
        .expect("utf-8")
}

/// `text` with `alt` replaced by `neu`, which must stand exactly once.
fn ersetzt(text: &str, alt: &str, neu: &str) -> String {
    assert_eq!(text.matches(alt).count(), 1, "{alt}");
    text.replacen(alt, neu, 1)
}

/// The JSON text of a path.
fn js(text: &str) -> String {
    json::text_schreiben(text)
}

/// `lauf.json` as the call of SL1 leaves it: only the entry inside the empty object.
fn erwartet() -> String {
    ersetzt(
        &lauf_alt(),
        "\"schluessel\": {}",
        &format!("\"schluessel\": {{\"lokal\": {}}}", js(SCHLUESSEL)),
    )
}

/// A machine for the tests: the two files of the run folder, every step written down.
struct Maschine {
    erhoeht: Result<bool, Ende>,
    dateien: RefCell<BTreeMap<String, Vec<u8>>>,
    /// An error of reading one of the two files.
    lesen: Option<(&'static str, route::Fehler)>,
    ersetzen: Option<route::Fehler>,
    /// What stands in `lauf.json` right before the replacement (another writer meanwhile).
    vorher: Option<Vec<u8>>,
    /// What the reading of step 3 gives after the replacement.
    nachher: Option<Vec<u8>>,
    ablauf: RefCell<Vec<String>>,
}

impl Maschine {
    fn mit(lauf: &str) -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert(
            VORGABE.to_owned(),
            paketdatei("vorgabe-vorlage.json").into_bytes(),
        );
        dateien.insert(LAUF.to_owned(), lauf.as_bytes().to_vec());
        Self {
            erhoeht: Ok(true),
            dateien: RefCell::new(dateien),
            lesen: None,
            ersetzen: None,
            vorher: None,
            nachher: None,
            ablauf: RefCell::new(Vec::new()),
        }
    }

    fn bytes(&self, pfad: &str) -> Vec<u8> {
        self.dateien.borrow().get(pfad).cloned().unwrap_or_default()
    }

    fn lauf(&self) -> Vec<u8> {
        self.bytes(LAUF)
    }

    fn schritte(&self) -> Vec<String> {
        self.ablauf.borrow().clone()
    }

    fn name(pfad: &str) -> &'static str {
        match pfad {
            VORGABE => "vorgabe",
            LAUF => "lauf",
            _ => panic!("fremder Pfad {pfad}"),
        }
    }
}

impl Schreiber for Maschine {
    fn ist_erhoeht(&self) -> Result<bool, Ende> {
        self.ablauf.borrow_mut().push("erhoeht".to_owned());
        self.erhoeht
    }
    fn person_sid(&self, konto: &str) -> Result<Sid, Ende> {
        self.ablauf.borrow_mut().push(format!("person {konto}"));
        Sid::aus_text(PERSON).map_err(|_| Ende::System)
    }
    fn vorgabe_pfad(&self, person: &Sid) -> Result<String, Ende> {
        assert_eq!(person.text(), PERSON);
        Ok(VORGABE.to_owned())
    }
    fn genau_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, route::Fehler> {
        assert_eq!(person.text(), PERSON);
        let name = Self::name(pfad);
        self.ablauf.borrow_mut().push(format!("lesen {name}"));
        if let Some((_, f)) = self.lesen.filter(|(n, _)| *n == name) {
            return Err(f);
        }
        self.dateien
            .borrow()
            .get(pfad)
            .cloned()
            .ok_or(route::Fehler::DateiFehlt)
    }
    fn genau_ersetzen(
        &self,
        pfad: &str,
        person: &Sid,
        alt: &[u8],
        neu: &[u8],
    ) -> Result<(), route::Fehler> {
        assert_eq!(person.text(), PERSON);
        let name = Self::name(pfad);
        self.ablauf.borrow_mut().push(format!("ersetzen {name}"));
        let mut d = self.dateien.borrow_mut();
        if let Some(v) = &self.vorher {
            d.insert(pfad.to_owned(), v.clone());
        }
        if let Some(f) = self.ersetzen {
            return Err(f);
        }
        if d.get(pfad).map(Vec::as_slice) != Some(alt) {
            return Err(route::Fehler::Veraendert);
        }
        d.insert(pfad.to_owned(), neu.to_vec());
        Ok(())
    }
    fn wie_lauf_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, route::Fehler> {
        assert_eq!(person.text(), PERSON);
        let name = Self::name(pfad);
        self.ablauf.borrow_mut().push(format!("nachlesen {name}"));
        if let Some(n) = &self.nachher {
            return Ok(n.clone());
        }
        self.dateien
            .borrow()
            .get(pfad)
            .cloned()
            .ok_or(route::Fehler::DateiFehlt)
    }
}

fn rufe(m: &Maschine, route: &str, pfad: &str) -> Ergebnis {
    ausfuehren(&["anna", route, pfad], m)
}

/// The key files of `bytes` as the reader of step 3 (`lauf::konfig_form::lesen_text_windows`, called by
/// `ablauf_win::konfig_lesen`) gives them.
fn gelesen(bytes: &[u8]) -> BTreeMap<String, PathBuf> {
    konfig_form::lesen_text_windows(bytes)
        .expect("reader of step 3")
        .schluessel
}

/// The steps of a call that writes `lauf.json`.
fn alle_schritte() -> Vec<&'static str> {
    vec![
        "erhoeht",
        "person anna",
        "lesen vorgabe",
        "lesen lauf",
        "ersetzen lauf",
        "nachlesen lauf",
    ]
}

#[test]
fn the_call() {
    assert_eq!(
        aufruf(&["anna", "lokal", SCHLUESSEL]),
        Ok(Aufruf {
            konto: "anna".to_owned(),
            route: "lokal".to_owned(),
            pfad: SCHLUESSEL.to_owned(),
        })
    );
    for a in [
        &[][..],
        &["anna"],
        &["anna", "lokal"],
        &["anna", "lokal", SCHLUESSEL, "x"],
        &["--konto", "lokal", SCHLUESSEL],
        &["anna", "--route", SCHLUESSEL],
        &["anna", "lokal", "--schluessel-datei"],
    ] {
        assert_eq!(aufruf(a), Err(Fehler::Ende(Ende::Aufruf)), "{a:?}");
    }
}

#[test]
fn the_key_path_is_set_and_read_again_as_step_3_reads_it() {
    let m = Maschine::mit(&lauf_alt());
    let e = rufe(&m, "lokal", SCHLUESSEL);
    assert_eq!((e.rc, e.strom), (0, Strom::Stdout), "{e:?}");
    assert_eq!(e.zeilen, vec![GESETZT.to_owned()]);
    assert_eq!(m.schritte(), alle_schritte());
    // the counter-check: the reader of step 3 gives exactly this key file for the route, and only it
    let mut soll = BTreeMap::new();
    soll.insert("lokal".to_owned(), PathBuf::from(SCHLUESSEL));
    assert_eq!(gelesen(&m.lauf()), soll);
    // every other value is the one of the old file
    let mut alt = konfig_form::lesen_text_windows(lauf_alt().as_bytes()).expect("old");
    alt.schluessel = soll;
    assert_eq!(konfig_form::lesen_text_windows(&m.lauf()), Some(alt));
    // vorgabe.json is only read
    assert_eq!(
        m.bytes(VORGABE),
        paketdatei("vorgabe-vorlage.json").into_bytes()
    );
}

#[test]
fn every_other_byte_of_the_file_stays() {
    let m = Maschine::mit(&lauf_alt());
    assert_eq!(rufe(&m, "lokal", SCHLUESSEL).rc, 0);
    assert_eq!(m.lauf(), erwartet().into_bytes());
    // own whitespace and a second entry: only the new entry comes in, behind the last one
    let anders = ersetzt(
        &lauf_alt(),
        "\"schluessel\": {}",
        "\"schluessel\" :{ \"andere\":\"C:\\\\k\\\\andere.txt\"\n\t}",
    );
    let m = Maschine::mit(&anders);
    assert_eq!(rufe(&m, "lokal", SCHLUESSEL).rc, 0);
    let soll = ersetzt(
        &anders,
        "\"C:\\\\k\\\\andere.txt\"\n\t}",
        &format!(
            "\"C:\\\\k\\\\andere.txt\", \"lokal\": {}\n\t}}",
            js(SCHLUESSEL)
        ),
    );
    assert_eq!(String::from_utf8(m.lauf()).expect("utf-8"), soll);
    assert_eq!(gelesen(&m.lauf()).len(), 2);
    // an entry that is there: only the bytes of its value change
    let neu = "D:\\schluessel\\lokal.txt";
    let m = Maschine::mit(&erwartet());
    let e = rufe(&m, "lokal", neu);
    assert_eq!(e.zeilen, vec![GESETZT.to_owned()]);
    assert_eq!(
        String::from_utf8(m.lauf()).expect("utf-8"),
        ersetzt(&erwartet(), &js(SCHLUESSEL), &js(neu))
    );
}

#[test]
fn the_template_gives_the_check_value_of_the_guide() {
    let alt = lauf_alt();
    assert_eq!(formate::kette::sha256_hex(alt.as_bytes()), ALT_PRUEFWERT);
    assert_eq!(alt.len(), 1500);
    let neu = neuer_inhalt(alt.as_bytes(), "lokal", SCHLUESSEL).expect("new");
    assert!(neu.byte_genau);
    assert_eq!(neu.bytes.len(), 1552);
    assert_eq!(formate::kette::sha256_hex(&neu.bytes), PRUEFWERT);
    assert_eq!(neu.bytes, erwartet().into_bytes());
}

#[test]
fn the_same_call_twice_writes_nothing_the_second_time() {
    let m = Maschine::mit(&lauf_alt());
    assert_eq!(rufe(&m, "lokal", SCHLUESSEL).rc, 0);
    let erste = m.lauf();
    m.ablauf.borrow_mut().clear();
    let e = rufe(&m, "lokal", SCHLUESSEL);
    assert_eq!((e.rc, e.zeilen.clone()), (0, vec![GESETZT.to_owned()]));
    assert_eq!(
        m.schritte(),
        vec![
            "erhoeht",
            "person anna",
            "lesen vorgabe",
            "lesen lauf",
            "nachlesen lauf"
        ],
        "no replacement"
    );
    assert_eq!(m.lauf(), erste);
}

#[test]
fn an_unknown_route_is_refused_and_nothing_is_written() {
    // without the form of a key: nothing is read
    for r in ["Lokal", "lo kal", "", "lokal/x"] {
        let m = Maschine::mit(&lauf_alt());
        let e = rufe(&m, r, SCHLUESSEL);
        assert_eq!(
            (e.rc, e.zeilen.clone()),
            (65, Fehler::Route.ergebnis().zeilen),
            "{r}"
        );
        assert!(m.schritte().is_empty(), "{r}");
    }
    // a cloud route of vorgabe.json and a route that is not there: vorgabe.json is read, lauf.json is not
    for r in ["copilot", "fehlt"] {
        let m = Maschine::mit(&lauf_alt());
        let e = rufe(&m, r, SCHLUESSEL);
        assert_eq!(
            (e.rc, e.zeilen.clone()),
            (65, Fehler::Route.ergebnis().zeilen),
            "{r}"
        );
        assert_eq!(
            m.schritte(),
            vec!["erhoeht", "person anna", "lesen vorgabe"],
            "{r}"
        );
        assert_eq!(m.lauf(), lauf_alt().into_bytes());
    }
}

#[test]
fn an_invalid_path_is_refused_and_nothing_is_read() {
    for p in [
        "",
        "schluessel.txt",
        "C:\\",
        "C:schluessel.txt",
        "C:\\Users\\beispiel\\",
        "C:\\Users\\beispiel\\schluessel.txt:strom",
        "C:\\Users\\..\\schluessel.txt",
        "\\\\server\\freigabe\\schluessel.txt",
        "\\\\.\\pipe\\beispiel",
        "\\\\?\\C:\\schluessel.txt",
        "/home/beispiel/schluessel.txt",
        "C:\\Users\\beispiel\\NUL",
    ] {
        let m = Maschine::mit(&lauf_alt());
        let e = rufe(&m, "lokal", p);
        assert_eq!((e.rc, e.strom), (65, Strom::Stderr), "{p}");
        assert_eq!(e.zeilen, Fehler::Pfad.ergebnis().zeilen, "{p}");
        assert!(m.schritte().is_empty(), "{p}");
    }
}

#[test]
fn without_elevation_nothing_is_read() {
    for (erhoeht, rc, code) in [
        (Ok(false), 77, Ende::NichtErhoeht),
        (Err(Ende::System), 70, Ende::System),
    ] {
        let mut m = Maschine::mit(&lauf_alt());
        m.erhoeht = erhoeht;
        let e = rufe(&m, "lokal", SCHLUESSEL);
        assert_eq!(e.rc, rc);
        assert_eq!(e.zeilen, vec![code.zeile()]);
        assert_eq!(m.schritte(), vec!["erhoeht"]);
        assert_eq!(m.lauf(), lauf_alt().into_bytes());
    }
}

#[test]
fn a_file_with_another_owner_or_list_is_never_written() {
    for (f, rc, code) in [
        (
            route::Fehler::DateiUnsicher,
            69,
            "wb.vorgabe_datei_unsicher:",
        ),
        (route::Fehler::DateiFehlt, 69, "wb.vorgabe_datei_fehlt:"),
        (route::Fehler::DateiForm(None), 69, "wb.vorgabe_datei_form:"),
        (route::Fehler::Ende(Ende::OrtFremd), 69, "wb.ort_fremd:"),
        (route::Fehler::Ende(Ende::System), 70, "wb.system:"),
    ] {
        for datei in ["vorgabe", "lauf"] {
            let mut m = Maschine::mit(&lauf_alt());
            m.lesen = Some((datei, f));
            let e = rufe(&m, "lokal", SCHLUESSEL);
            assert_eq!(e.rc, rc, "{f:?} {datei}");
            assert!(e.zeilen[0].starts_with(code), "{e:?}");
            // the line names the file that failed
            if code.starts_with("wb.vorgabe_") {
                let ende = if datei == "lauf" {
                    "(lauf)."
                } else {
                    "(vorgabe)."
                };
                assert!(e.zeilen[0].ends_with(ende), "{e:?}");
            }
            assert!(!m.schritte().iter().any(|s| s.starts_with("ersetzen")));
            assert_eq!(m.lauf(), lauf_alt().into_bytes());
        }
    }
}

#[test]
fn the_ends_of_the_machine_on_lauf_json_have_their_codes() {
    for (f, soll) in [
        (
            route::Fehler::Ende(Ende::OrtFremd),
            Fehler::Ende(Ende::OrtFremd),
        ),
        (route::Fehler::DateiFehlt, Fehler::DateiFehlt),
        (route::Fehler::DateiUnsicher, Fehler::DateiUnsicher),
        (route::Fehler::DateiForm(None), Fehler::DateiForm),
        (
            route::Fehler::DateiForm(Some("einst.json_ungueltig")),
            Fehler::DateiForm,
        ),
        (route::Fehler::Veraendert, Fehler::Veraendert),
        (route::Fehler::Belegt, Fehler::Belegt),
        (route::Fehler::RouteArt, Fehler::Ende(Ende::System)),
        (route::Fehler::Wert(None), Fehler::Ende(Ende::System)),
        (route::Fehler::Nachpruefung, Fehler::Ende(Ende::System)),
    ] {
        assert_eq!(lauf_fehler(f), soll, "{f:?}");
    }
}

#[test]
fn an_old_file_against_the_reader_of_step_3_is_never_written() {
    for kaputt in [
        ersetzt(&lauf_alt(), "\"fassung\": 1", "\"fassung\": 2"),
        ersetzt(
            &lauf_alt(),
            "\"ca_zulassung\": \"offen\"",
            "\"ca_zulassung\": \"x\"",
        ),
        ersetzt(
            &lauf_alt(),
            "\"schluessel\": {}",
            "\"schluessel\": {\"lokal\": 1}",
        ),
        ersetzt(
            &lauf_alt(),
            "\"schluessel\": {}",
            "\"schluessel\": {\"lokal\": \"/home/x\"}",
        ),
        "{".to_owned(),
    ] {
        let m = Maschine::mit(&kaputt);
        let e = rufe(&m, "lokal", SCHLUESSEL);
        assert_eq!(e.rc, 69, "{kaputt}");
        assert_eq!(e.zeilen, Fehler::DateiForm.ergebnis().zeilen);
        assert_eq!(m.lauf(), kaputt.into_bytes());
        assert!(!m.schritte().iter().any(|s| s.starts_with("ersetzen")));
    }
}

#[test]
fn a_broken_vorgabe_json_ends_with_its_code_and_nothing_is_written() {
    let m = Maschine::mit(&lauf_alt());
    m.dateien
        .borrow_mut()
        .insert(VORGABE.to_owned(), b"{\"fassung\": 9}".to_vec());
    let e = rufe(&m, "lokal", SCHLUESSEL);
    assert_eq!(e.rc, 69);
    assert!(
        e.zeilen[0].starts_with("wb.vorgabe_datei_form:")
            && e.zeilen[0].contains("(vorgabe, einst."),
        "{e:?}"
    );
    assert_eq!(
        m.schritte(),
        vec!["erhoeht", "person anna", "lesen vorgabe"]
    );
    assert_eq!(m.lauf(), lauf_alt().into_bytes());
}

#[test]
fn a_file_changed_before_the_replacement_is_not_written() {
    let mut m = Maschine::mit(&lauf_alt());
    let fremd = ersetzt(
        &lauf_alt(),
        "\"ca_zulassung\": \"offen\"",
        "\"ca_zulassung\": \"abgelehnt\"",
    );
    m.vorher = Some(fremd.clone().into_bytes());
    let e = rufe(&m, "lokal", SCHLUESSEL);
    assert_eq!(e.rc, 75);
    assert_eq!(e.zeilen, Fehler::Veraendert.ergebnis().zeilen);
    // the file holds what the other writer wrote, not the content of the call
    assert_eq!(m.lauf(), fremd.into_bytes());
    assert!(!m.schritte().iter().any(|s| s.starts_with("nachlesen")));
}

#[test]
fn a_failed_replacement_leaves_the_file() {
    for (f, rc) in [
        (route::Fehler::Belegt, 75),
        (route::Fehler::Veraendert, 75),
        (route::Fehler::DateiUnsicher, 69),
        (route::Fehler::Ende(Ende::System), 70),
    ] {
        let mut m = Maschine::mit(&lauf_alt());
        m.ersetzen = Some(f);
        let e = rufe(&m, "lokal", SCHLUESSEL);
        assert_eq!(e.rc, rc, "{f:?}");
        assert_eq!(m.lauf(), lauf_alt().into_bytes());
    }
}

#[test]
fn a_file_that_fails_the_reader_afterwards_is_70() {
    for nachher in [lauf_alt().into_bytes(), b"{".to_vec()] {
        let mut m = Maschine::mit(&lauf_alt());
        m.nachher = Some(nachher);
        let e = rufe(&m, "lokal", SCHLUESSEL);
        assert_eq!(e.rc, 70);
        assert_eq!(e.zeilen, Fehler::Nachpruefung.ergebnis().zeilen);
        assert_eq!(m.schritte(), alle_schritte());
    }
}

#[test]
fn a_value_in_another_writing_gives_the_file_anew() {
    // the old path with `\u0043` for `C`: the bytes of its value stand nowhere in the writing of `json::text_schreiben`
    let alt = ersetzt(
        &lauf_alt(),
        "\"schluessel\": {}",
        "\"schluessel\": {\"lokal\": \"\\u0043:\\\\alt.txt\"}",
    );
    let m = Maschine::mit(&alt);
    let e = rufe(&m, "lokal", SCHLUESSEL);
    assert_eq!(e.rc, 0, "{e:?}");
    assert_eq!(
        e.zeilen,
        vec![GESETZT.to_owned(), NEU_GESCHRIEBEN.to_owned()]
    );
    // the form of `wb laufordner anlegen`: the file of SL1 byte for byte
    assert_eq!(
        m.lauf(),
        erwartet()
            .replace(
                &format!("{{\"lokal\": {}}}", js(SCHLUESSEL)),
                &format!("{{\n    \"lokal\": {}\n  }}", js(SCHLUESSEL))
            )
            .into_bytes()
    );
    assert_eq!(
        gelesen(&m.lauf()).get("lokal"),
        Some(&PathBuf::from(SCHLUESSEL))
    );
}

#[test]
fn a_content_over_the_bound_is_refused() {
    let lang = "a".repeat(200);
    let mut alt = lauf_alt();
    // fill the file close to the bound with entries of other routes
    let mut eintraege: Vec<String> = Vec::new();
    loop {
        let naechster = format!("\"r{}\": \"C:\\\\{lang}\"", eintraege.len());
        if alt.len() + eintraege.join(", ").len() + naechster.len() + 2 > 65_300 {
            break;
        }
        eintraege.push(naechster);
    }
    alt = ersetzt(
        &alt,
        "\"schluessel\": {}",
        &format!("\"schluessel\": {{{}}}", eintraege.join(", ")),
    );
    assert!(
        u64::try_from(alt.len()).is_ok_and(|n| n <= konfig_form::KONFIG_MAX),
        "{}",
        alt.len()
    );
    let m = Maschine::mit(&alt);
    // about 820 bytes more: over the bound from every length the loop leaves (at least 65 300 - 212)
    let e = rufe(&m, "lokal", &format!("C:\\{lang}\\{lang}\\{lang}\\{lang}"));
    assert_eq!(e.rc, 65, "{e:?}");
    assert_eq!(e.zeilen, Fehler::Wert.ergebnis().zeilen);
    assert_eq!(m.lauf(), alt.into_bytes());
}

#[test]
fn the_path_of_lauf_json_lies_next_to_vorgabe_json() {
    assert_eq!(lauf_pfad(VORGABE).as_deref(), Some(LAUF));
    assert_eq!(lauf_pfad(&format!("{ORDNER}\\lauf.json")), None);
    assert_eq!(lauf_pfad("vorgabe.json"), None);
    assert_eq!(lauf_pfad("C:\\xvorgabe.json"), None);
}

#[test]
fn every_line_is_ascii_and_short() {
    let mut zeilen = vec![GESETZT.to_owned(), NEU_GESCHRIEBEN.to_owned()];
    for f in [
        Fehler::Route,
        Fehler::Pfad,
        Fehler::DateiFehlt,
        Fehler::DateiUnsicher,
        Fehler::DateiForm,
        Fehler::Wert,
        Fehler::Veraendert,
        Fehler::Belegt,
        Fehler::Nachpruefung,
    ] {
        let e = f.ergebnis();
        assert_eq!(e.strom, Strom::Stderr);
        zeilen.extend(e.zeilen);
    }
    for z in zeilen {
        assert!(z.is_ascii() && z.len() <= 200, "{z}");
        assert!(
            z.starts_with("wb.vorgabe_") && z.ends_with("(lauf)."),
            "{z}"
        );
        // no path, no SID, no quoted value
        assert!(
            !z.contains(":\\") && !z.contains("S-1-") && !z.contains('"'),
            "{z}"
        );
    }
}
