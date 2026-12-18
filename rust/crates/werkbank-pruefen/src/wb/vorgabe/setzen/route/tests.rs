use super::*;
use std::cell::RefCell;

const PERSON: &str = "S-1-5-21-1-2-3-1001";
const PFAD: &str = "C:\\ProgramData\\agent-workbench\\lauf\\S-1-5-21-1-2-3-1001\\vorgabe.json";
const ZIEL: &str = "https://llm.firma.example:8443/v1";
const MODELL: &str = "qwen3:14b";

/// The values of the route `lokal` in the template.
const ALT_ZIEL: &str = "\"ziel\": \"http://127.0.0.1:11434/v1\"";
const ALT_MODELL: &str = "\"modell\": \"qwen3:8b\"";

/// The check value of the guide for the team tests (package contract, part "wb vorgabe", case RL1).
const PRUEFWERT: &str = "e29020ce427ec79ee94d0da87fc053ebcaf929ea3d9ff4719cc1e55501f38b3d";

/// The template of `vorgabe.json` that `wb laufordner anlegen` copies unchanged.
fn vorlage() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../paket/windows-x64/vorgabe-vorlage.json"),
    )
    .expect("vorgabe-vorlage.json")
}

/// `text` with `alt` replaced by `neu`, which must stand exactly once.
fn ersetzt(text: &str, alt: &str, neu: &str) -> String {
    assert_eq!(text.matches(alt).count(), 1, "{alt}");
    text.replacen(alt, neu, 1)
}

/// The template as the call of RL1 leaves it: only the two values changed.
fn erwartet() -> String {
    let t = ersetzt(&vorlage(), ALT_ZIEL, &format!("\"ziel\": \"{ZIEL}\""));
    ersetzt(&t, ALT_MODELL, &format!("\"modell\": \"{MODELL}\""))
}

/// A machine for the tests: the one file, every step written down.
struct Maschine {
    erhoeht: Result<bool, Ende>,
    datei: RefCell<Option<Vec<u8>>>,
    lesen: Option<Fehler>,
    ersetzen: Option<Fehler>,
    /// What the reading of step 4a gives after the replacement (a machine that changes the file meanwhile).
    nachher: Option<Vec<u8>>,
    ablauf: RefCell<Vec<String>>,
}

impl Maschine {
    fn mit(text: &str) -> Self {
        Self {
            erhoeht: Ok(true),
            datei: RefCell::new(Some(text.as_bytes().to_vec())),
            lesen: None,
            ersetzen: None,
            nachher: None,
            ablauf: RefCell::new(Vec::new()),
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.datei.borrow().clone().unwrap_or_default()
    }

    fn schritte(&self) -> Vec<String> {
        self.ablauf.borrow().clone()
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
        Ok(PFAD.to_owned())
    }
    fn genau_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
        assert_eq!((pfad, person.text().as_str()), (PFAD, PERSON));
        self.ablauf.borrow_mut().push("lesen".to_owned());
        if let Some(f) = self.lesen {
            return Err(f);
        }
        self.datei.borrow().clone().ok_or(Fehler::DateiFehlt)
    }
    fn genau_ersetzen(
        &self,
        pfad: &str,
        person: &Sid,
        alt: &[u8],
        neu: &[u8],
    ) -> Result<(), Fehler> {
        assert_eq!((pfad, person.text().as_str()), (PFAD, PERSON));
        self.ablauf.borrow_mut().push("ersetzen".to_owned());
        if let Some(f) = self.ersetzen {
            return Err(f);
        }
        let mut d = self.datei.borrow_mut();
        if d.as_deref() != Some(alt) {
            return Err(Fehler::Veraendert);
        }
        *d = Some(neu.to_vec());
        Ok(())
    }
    fn wie_lauf_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
        assert_eq!((pfad, person.text().as_str()), (PFAD, PERSON));
        self.ablauf.borrow_mut().push("nachlesen".to_owned());
        if let Some(n) = &self.nachher {
            return Ok(n.clone());
        }
        self.datei.borrow().clone().ok_or(Fehler::DateiFehlt)
    }
}

fn rufe(m: &Maschine, ziel: &str, modell: &str) -> Ergebnis {
    ausfuehren(&["anna", "--ziel", ziel, "--modell", modell], m)
}

/// The route `lokal` as the reader of step 4a (`einstellungen::lesen`, called by `ablauf_win::vorgabe_lesen`) gives it: kind,
/// `ziel` as written, host, port and model.
fn gelesen(bytes: &[u8]) -> (Routenart, Option<String>, String, u16, Option<String>) {
    let e = einstellungen::lesen(bytes).expect("contract 2");
    let r = e.route(ROUTE).expect("route lokal");
    let z = r.ziel().expect("ziel");
    (
        r.art(),
        lokal_ziel(bytes),
        z.host().to_owned(),
        z.port(),
        r.modell().map(str::to_owned),
    )
}

#[test]
fn the_call() {
    assert_eq!(
        aufruf(&["anna", "--modell", MODELL, "--ziel", ZIEL]),
        Ok(Aufruf {
            konto: "anna".to_owned(),
            ziel: ZIEL.to_owned(),
            modell: MODELL.to_owned(),
        })
    );
    for a in [
        &[][..],
        &["anna"],
        &["anna", "--ziel", ZIEL],
        &["anna", "--ziel", ZIEL, "--modell"],
        &["anna", "--ziel", ZIEL, "--ziel", ZIEL],
        &["anna", "--modell", MODELL, "--modell", MODELL],
        &["anna", "--ziel", "--modell", "--modell", MODELL],
        &["anna", "--ziel", ZIEL, "--x", MODELL],
        &["--ziel", ZIEL, "--modell", MODELL],
        &[
            "anna",
            "--ziel",
            ZIEL,
            "--modell",
            MODELL,
            "--schluessel-datei",
            "C:\\k",
        ],
    ] {
        assert_eq!(aufruf(a), Err(Ende::Aufruf), "{a:?}");
    }
}

#[test]
fn without_the_model_the_call_is_64_and_nothing_is_read() {
    let m = Maschine::mit(&vorlage());
    let e = ausfuehren(&["anna", "--ziel", ZIEL], &m);
    assert_eq!((e.rc, e.strom), (64, Strom::Stderr));
    assert_eq!(e.zeilen, vec![Ende::Aufruf.zeile()]);
    assert!(m.schritte().is_empty(), "nothing is read");
    assert_eq!(m.bytes(), vorlage().into_bytes());
}

#[test]
fn the_route_is_set_and_read_again_as_step_4a_reads_it() {
    let m = Maschine::mit(&vorlage());
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!((e.rc, e.strom), (0, Strom::Stdout), "{e:?}");
    assert_eq!(e.zeilen, vec![GESETZT.to_owned()]);
    assert_eq!(
        m.schritte(),
        vec!["erhoeht", "person anna", "lesen", "ersetzen", "nachlesen"]
    );
    // the counter-check: the reader of step 4a takes the route with exactly this target and model
    assert_eq!(
        gelesen(&m.bytes()),
        (
            Routenart::Lokal,
            Some(ZIEL.to_owned()),
            "llm.firma.example".to_owned(),
            8443,
            Some(MODELL.to_owned())
        )
    );
}

#[test]
fn every_other_byte_of_the_file_stays() {
    let m = Maschine::mit(&vorlage());
    assert_eq!(rufe(&m, ZIEL, MODELL).rc, 0);
    assert_eq!(String::from_utf8(m.bytes()).expect("utf-8"), erwartet());
    // the other route, the customers, the harness and the effort are the same values as before
    let alt = einstellungen::lesen(vorlage().as_bytes()).expect("alt");
    let neu = einstellungen::lesen(&m.bytes()).expect("neu");
    assert_eq!(alt.route("copilot"), neu.route("copilot"));
    assert_eq!(alt.klassen(), neu.klassen());
    assert_eq!(alt.routen().len(), neu.routen().len());
    // also with whitespace of its own around the old values
    let eigen = ersetzt(
        &vorlage(),
        ALT_ZIEL,
        "\"ziel\"  :\t\"http://127.0.0.1:11434/v1\"",
    );
    let m = Maschine::mit(&eigen);
    assert_eq!(rufe(&m, ZIEL, MODELL).zeilen, vec![GESETZT.to_owned()]);
    let erwartet = ersetzt(
        &ersetzt(
            &eigen,
            "\"http://127.0.0.1:11434/v1\"",
            &format!("\"{ZIEL}\""),
        ),
        ALT_MODELL,
        &format!("\"modell\": \"{MODELL}\""),
    );
    assert_eq!(String::from_utf8(m.bytes()).expect("utf-8"), erwartet);
}

#[test]
fn the_template_gives_the_check_value_of_the_guide() {
    let neu = neuer_inhalt(vorlage().as_bytes(), ZIEL, MODELL).expect("neu");
    assert!(neu.byte_genau);
    assert_eq!(neu.bytes.len(), 3265);
    assert_eq!(formate::kette::sha256_hex(&neu.bytes), PRUEFWERT);
}

#[test]
fn the_same_call_twice_writes_nothing_the_second_time() {
    let m = Maschine::mit(&erwartet());
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 0, "{e:?}");
    assert_eq!(
        m.schritte(),
        vec!["erhoeht", "person anna", "lesen", "nachlesen"]
    );
    assert_eq!(String::from_utf8(m.bytes()).expect("utf-8"), erwartet());
}

#[test]
fn a_route_without_model_gets_one_behind_its_target() {
    let ohne = ersetzt(&vorlage(), &format!(",\n   {ALT_MODELL}"), "");
    assert!(
        einstellungen::lesen(ohne.as_bytes())
            .expect("valid")
            .route(ROUTE)
            .and_then(|r| r.modell())
            .is_none()
    );
    let m = Maschine::mit(&ohne);
    assert_eq!(rufe(&m, ZIEL, MODELL).zeilen, vec![GESETZT.to_owned()]);
    let erwartet = ersetzt(
        &ohne,
        ALT_ZIEL,
        &format!("\"ziel\": \"{ZIEL}\", \"modell\": \"{MODELL}\""),
    );
    assert_eq!(String::from_utf8(m.bytes()).expect("utf-8"), erwartet);
    assert_eq!(gelesen(&m.bytes()).4.as_deref(), Some(MODELL));
}

/// The template without the route `lokal` and without the customer entry that names it.
fn ohne_route() -> String {
    let t = vorlage();
    let von = t
        .find(",\n  {\n   \"schluessel\": \"lokal\"")
        .expect("route lokal");
    let bis = von + t[von..].find("\n  }").expect("end of the route") + "\n  }".len();
    let ohne = format!("{}{}", &t[..von], &t[bis..]);
    ersetzt(
        &ohne,
        "\"erlaubt\": [\n    \"lokal\"\n   ]",
        "\"erlaubt\": []",
    )
}

#[test]
fn a_missing_route_comes_at_the_end_of_the_routes() {
    let ohne = ohne_route();
    let alt = einstellungen::lesen(ohne.as_bytes()).expect("valid without the route");
    assert!(alt.route(ROUTE).is_none());
    let m = Maschine::mit(&ohne);
    assert_eq!(rufe(&m, ZIEL, MODELL).zeilen, vec![GESETZT.to_owned()]);
    let neu = String::from_utf8(m.bytes()).expect("utf-8");
    let route = format!(
        ", {{\"schluessel\": \"lokal\", \"art\": \"lokal\", \"klasse\": \"customer\", \"ziel\": \"{ZIEL}\", \"modell\": \"{MODELL}\", \"netzziele\": []}}"
    );
    // the route stands right behind the last route; every other byte stays
    let stelle = ohne.find("\n ],\n \"kunden\"").expect("end of the routes");
    assert_eq!(
        neu,
        format!("{}{route}{}", &ohne[..stelle], &ohne[stelle..])
    );
    let e = einstellungen::lesen(neu.as_bytes()).expect("contract 2");
    let r = e.route(ROUTE).expect("route lokal");
    assert_eq!(r.klasse(), "customer");
    assert_eq!(e.routen().len(), alt.routen().len() + 1);
    assert_eq!(gelesen(neu.as_bytes()).1.as_deref(), Some(ZIEL));
}

#[test]
fn a_value_in_another_writing_gives_the_file_anew() {
    // `\/` is a valid escape of JSON, but the old value then stands at no place in the writing of the contract
    let anders = ersetzt(
        &vorlage(),
        ALT_ZIEL,
        "\"ziel\": \"http:\\/\\/127.0.0.1:11434\\/v1\"",
    );
    let m = Maschine::mit(&anders);
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 0, "{e:?}");
    assert_eq!(
        e.zeilen,
        vec![GESETZT.to_owned(), NEU_GESCHRIEBEN.to_owned()]
    );
    // the tree is written anew in the form of the template, so the result equals the one of the template
    assert_eq!(String::from_utf8(m.bytes()).expect("utf-8"), erwartet());
}

#[test]
fn an_invalid_target_is_refused_with_the_code_of_the_reader() {
    for (ziel, code) in [
        ("http://10.0.0.5:8000/v1", "einst.ziel_host"),
        ("http://127.0.0.1:11434", "einst.ziel_form"),
        ("http://127.0.0.1:0/v1", "einst.ziel_port"),
        ("ftp://127.0.0.1:21/v1", "einst.ziel_schema"),
    ] {
        let m = Maschine::mit(&vorlage());
        let e = rufe(&m, ziel, MODELL);
        assert_eq!((e.rc, e.strom), (65, Strom::Stderr), "{ziel}");
        assert_eq!(
            e.zeilen,
            vec![Fehler::Wert(Some(code)).ergebnis().zeilen[0].clone()],
            "{ziel}"
        );
        assert!(e.zeilen[0].starts_with("wb.vorgabe_wert: "));
        assert!(!e.zeilen[0].contains(ziel), "no value in the line");
        assert_eq!(m.bytes(), vorlage().into_bytes(), "{ziel}");
        assert!(!m.schritte().contains(&"ersetzen".to_owned()), "{ziel}");
    }
}

#[test]
fn an_invalid_model_is_refused_and_nothing_is_written() {
    let m = Maschine::mit(&vorlage());
    let e = rufe(&m, ZIEL, "qwen 3");
    assert_eq!(e.rc, 65);
    assert_eq!(
        e.zeilen,
        Fehler::Wert(Some("einst.modell_form")).ergebnis().zeilen
    );
    assert_eq!(m.bytes(), vorlage().into_bytes());
}

#[test]
fn without_elevation_nothing_is_read() {
    let mut m = Maschine::mit(&vorlage());
    m.erhoeht = Ok(false);
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 77);
    assert_eq!(e.zeilen, vec![Ende::NichtErhoeht.zeile()]);
    assert_eq!(m.schritte(), vec!["erhoeht"]);
    m.erhoeht = Err(Ende::System);
    assert_eq!(rufe(&m, ZIEL, MODELL).rc, 70);
    assert_eq!(m.bytes(), vorlage().into_bytes());
}

#[test]
fn a_file_with_another_owner_or_list_is_never_written() {
    for (f, rc, code) in [
        (Fehler::DateiUnsicher, 69, "wb.vorgabe_datei_unsicher:"),
        (Fehler::DateiFehlt, 69, "wb.vorgabe_datei_fehlt:"),
        (Fehler::Ende(Ende::OrtFremd), 69, "wb.ort_fremd:"),
    ] {
        let mut m = Maschine::mit(&vorlage());
        m.lesen = Some(f);
        let e = rufe(&m, ZIEL, MODELL);
        assert_eq!(e.rc, rc, "{f:?}");
        assert!(e.zeilen[0].starts_with(code), "{e:?}");
        assert_eq!(m.schritte(), vec!["erhoeht", "person anna", "lesen"]);
        assert_eq!(m.bytes(), vorlage().into_bytes());
    }
}

#[test]
fn the_errors_of_winsys_have_their_ends() {
    for (f, ende) in [
        (winsys::Fehler::Fehlt, Fehler::DateiFehlt),
        (winsys::Fehler::Umgelenkt, Fehler::DateiUnsicher),
        (winsys::Fehler::Art, Fehler::DateiUnsicher),
        (winsys::Fehler::Fremd, Fehler::DateiUnsicher),
        (winsys::Fehler::Offen, Fehler::DateiUnsicher),
        (winsys::Fehler::ZuLang, Fehler::DateiForm(None)),
        (winsys::Fehler::Volume, Fehler::Ende(Ende::OrtFremd)),
        (winsys::Fehler::Form, Fehler::Ende(Ende::OrtFremd)),
        (winsys::Fehler::System, Fehler::Ende(Ende::System)),
        (winsys::Fehler::Os(5), Fehler::Ende(Ende::System)),
        (winsys::Fehler::Zurueckgelesen, Fehler::Ende(Ende::System)),
    ] {
        assert_eq!(datei_fehler(f), ende, "{f:?}");
    }
    assert_eq!(
        ersetzen_fehler(winsys::Fehler::Os(BELEGT_OS)),
        Fehler::Belegt
    );
    assert_eq!(
        ersetzen_fehler(winsys::Fehler::Zurueckgelesen),
        Fehler::Ende(Ende::System)
    );
    assert_eq!(
        ersetzen_fehler(winsys::Fehler::Offen),
        Fehler::DateiUnsicher
    );
    assert_eq!(
        datei_fehler(winsys::Fehler::Os(BELEGT_OS)),
        Fehler::Ende(Ende::System)
    );
}

#[test]
fn an_old_file_against_contract_2_is_never_written() {
    let kaputt = ersetzt(&vorlage(), "\"fassung\": 2", "\"fassung\": 9");
    let m = Maschine::mit(&kaputt);
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 69, "{e:?}");
    assert!(e.zeilen[0].starts_with("wb.vorgabe_datei_form: "));
    assert!(e.zeilen[0].contains("(vorgabe, einst."), "{e:?}");
    assert_eq!(m.bytes(), kaputt.into_bytes());
    assert!(!m.schritte().contains(&"ersetzen".to_owned()));
}

#[test]
fn a_route_lokal_of_the_cloud_is_never_changed() {
    let cloud = ersetzt(
        &ohne_route(),
        "\"schluessel\": \"copilot\",\n   \"art\": \"cloud\"",
        "\"schluessel\": \"lokal\",\n   \"art\": \"cloud\"",
    );
    let m = Maschine::mit(&cloud);
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 65, "{e:?}");
    assert_eq!(e.zeilen, Fehler::RouteArt.ergebnis().zeilen);
    assert_eq!(m.bytes(), cloud.into_bytes());
}

#[test]
fn a_failed_replacement_leaves_the_file() {
    for f in [
        Fehler::Veraendert,
        Fehler::Belegt,
        Fehler::DateiUnsicher,
        Fehler::Ende(Ende::System),
    ] {
        let mut m = Maschine::mit(&vorlage());
        m.ersetzen = Some(f);
        let e = rufe(&m, ZIEL, MODELL);
        assert_eq!(e.zeilen, f.ergebnis().zeilen, "{f:?}");
        assert_eq!(m.bytes(), vorlage().into_bytes(), "{f:?}");
        assert!(!m.schritte().contains(&"nachlesen".to_owned()));
    }
    assert_eq!(Fehler::Veraendert.ergebnis().rc, 75);
    assert_eq!(Fehler::Belegt.ergebnis().rc, 75);
}

#[test]
fn a_file_changed_before_the_replacement_is_not_written() {
    // the machine compares the old bytes as `winsys::verwaltet_ersetzen` does
    struct Wechsel(Maschine);
    impl Schreiber for Wechsel {
        fn ist_erhoeht(&self) -> Result<bool, Ende> {
            self.0.ist_erhoeht()
        }
        fn person_sid(&self, konto: &str) -> Result<Sid, Ende> {
            self.0.person_sid(konto)
        }
        fn vorgabe_pfad(&self, person: &Sid) -> Result<String, Ende> {
            self.0.vorgabe_pfad(person)
        }
        fn genau_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
            let b = self.0.genau_lesen(pfad, person);
            // someone else writes the file right after it was read
            *self.0.datei.borrow_mut() = Some(b"{}".to_vec());
            b
        }
        fn genau_ersetzen(
            &self,
            pfad: &str,
            person: &Sid,
            alt: &[u8],
            neu: &[u8],
        ) -> Result<(), Fehler> {
            self.0.genau_ersetzen(pfad, person, alt, neu)
        }
        fn wie_lauf_lesen(&self, pfad: &str, person: &Sid) -> Result<Vec<u8>, Fehler> {
            self.0.wie_lauf_lesen(pfad, person)
        }
    }
    let w = Wechsel(Maschine::mit(&vorlage()));
    let e = ausfuehren(&["anna", "--ziel", ZIEL, "--modell", MODELL], &w);
    assert_eq!(e.rc, 75, "{e:?}");
    assert_eq!(e.zeilen, Fehler::Veraendert.ergebnis().zeilen);
    assert_eq!(w.0.bytes(), b"{}".to_vec());
}

#[test]
fn a_file_that_fails_the_reader_afterwards_is_70() {
    let mut m = Maschine::mit(&vorlage());
    m.nachher = Some(vorlage().into_bytes());
    let e = rufe(&m, ZIEL, MODELL);
    assert_eq!(e.rc, 70, "{e:?}");
    assert_eq!(e.zeilen, Fehler::Nachpruefung.ergebnis().zeilen);
    m.nachher = Some(b"{".to_vec());
    assert_eq!(rufe(&m, ZIEL, MODELL).rc, 70);
}

#[test]
fn a_content_over_the_bound_is_refused() {
    let gross = vec![b' '; usize::try_from(VORGABE_MAX).expect("bound")];
    let mut text = vorlage().into_bytes();
    text.extend_from_slice(&gross);
    assert_eq!(
        pruefen(&text, "http://127.0.0.1:11434/v1", "qwen3:8b"),
        Err(None)
    );
    assert_eq!(
        pruefen(
            vorlage().as_bytes(),
            "http://127.0.0.1:11434/v1",
            "qwen3:8b"
        ),
        Ok(())
    );
    assert_eq!(
        pruefen(vorlage().as_bytes(), ZIEL, "qwen3:8b"),
        Err(None),
        "another target"
    );
    assert_eq!(
        pruefen(vorlage().as_bytes(), "http://127.0.0.1:11434/v1", MODELL),
        Err(None),
        "another model"
    );
}

#[test]
fn every_line_is_ascii_and_short() {
    let mut zeilen = vec![GESETZT.to_owned(), NEU_GESCHRIEBEN.to_owned()];
    for f in [
        Fehler::DateiFehlt,
        Fehler::DateiUnsicher,
        Fehler::DateiForm(None),
        Fehler::DateiForm(Some("einst.json_ungueltig")),
        Fehler::RouteArt,
        Fehler::Wert(None),
        Fehler::Wert(Some("einst.ziel_host")),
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
        assert!(z.starts_with("wb.vorgabe_"), "{z}");
        assert!(
            z.ends_with("(vorgabe).") || z.contains("(vorgabe, einst."),
            "{z}"
        );
    }
}
