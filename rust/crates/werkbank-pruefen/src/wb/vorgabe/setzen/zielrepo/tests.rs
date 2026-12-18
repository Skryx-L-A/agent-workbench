use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// A change of the machine before a call.
type Fall = Box<dyn Fn(&mut Maschine)>;

const UID: u32 = 1000;
const KONTO: &str = "anna";
const URL: &str = "https://git.firma.example/team/produkt.git";
const EINTRAG: &str = "git.firma.example/team/produkt";
const OPTIONEN: &str = "/var/lib/werkbank/ausfuhrtor/1000/optionen.json";

/// The default of the package after the installation (package contract, part "Hookordner des Ausfuhrtors"), without line feed.
const VORGABE: &[u8] = b"{\"push_tor\":{\"zielrepos\":[]}}";

/// The check value of the guide for the team tests (package contract, part "wb vorgabe", case ZR1): SHA-256 of the file after the
/// call on [`VORGABE`].
const PRUEFWERT: &str = "ad02330c5d0d5854100a97cc75afa4834cb48fe9b804e3e63d36348ee34bc9b6";

/// The check value of [`VORGABE`] itself.
const VORGABE_PRUEFWERT: &str = "f3577b767ab175e0040e648f642e4ebd107f417e473c4e9f273dbfcc019a339b";

/// The new content after the call on [`VORGABE`].
const ERWARTET: &str = "{\"push_tor\":{\"zielrepos\":[\"git.firma.example/team/produkt\"]}}";

/// `hook.json` of the package for the uid 1000 (package plan of the export gate under Linux).
fn hook_json(konto: u32, optionen: &str) -> Vec<u8> {
    format!(
        r#"{{"fassung":1,"konto":"{konto}","optionen":"{optionen}","pflichten":"/var/lib/werkbank/ausfuhrtor/{konto}/pflichten.json"}}"#
    )
    .into_bytes()
}

/// A machine for the tests: the files by path, the answers set by the test, every step written down.
struct Maschine {
    root: Result<bool, Ende>,
    uid: Result<u32, Ende>,
    dateien: RefCell<BTreeMap<String, Vec<u8>>>,
    /// The end of the reading of a path, in place of its bytes.
    lesefehler: BTreeMap<String, Fehler>,
    /// The end of the replacement, in place of the write.
    tauschfehler: Option<Fehler>,
    /// Bytes another writer puts into the options file right before the replacement.
    dazwischen: Option<Vec<u8>>,
    /// Bytes the reading on the way of the hook gives after the replacement, in place of the file.
    nachher: Option<Vec<u8>>,
    schritte: RefCell<Vec<String>>,
}

impl Maschine {
    fn mit(optionen: &[u8]) -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert(hook_pfad(UID), hook_json(UID, OPTIONEN));
        dateien.insert(OPTIONEN.to_owned(), optionen.to_vec());
        Self {
            root: Ok(true),
            uid: Ok(UID),
            dateien: RefCell::new(dateien),
            lesefehler: BTreeMap::new(),
            tauschfehler: None,
            dazwischen: None,
            nachher: None,
            schritte: RefCell::new(Vec::new()),
        }
    }

    fn schritt(&self, s: &str) {
        self.schritte.borrow_mut().push(s.to_owned());
    }

    fn schritte(&self) -> Vec<String> {
        self.schritte.borrow().clone()
    }

    fn datei(&self, pfad: &str) -> Vec<u8> {
        self.dateien.borrow().get(pfad).cloned().unwrap_or_default()
    }

    fn lies(&self, pfad: &str, fehlt: Fehler) -> Result<Vec<u8>, Fehler> {
        if let Some(f) = self.lesefehler.get(pfad) {
            return Err(*f);
        }
        self.dateien.borrow().get(pfad).cloned().ok_or(fehlt)
    }
}

impl Schreiber for Maschine {
    fn als_root(&self) -> Result<bool, Ende> {
        self.schritt("root");
        self.root
    }
    fn uid_von(&self, konto: &str) -> Result<u32, Ende> {
        self.schritt(&format!("uid {konto}"));
        self.uid
    }
    fn hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        self.schritt("lesen hook");
        self.lies(pfad, Fehler::DateiFehlt(Datei::Hook))
    }
    fn optionen_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        self.schritt("lesen optionen");
        self.lies(pfad, Fehler::DateiFehlt(Datei::Optionen))
    }
    fn optionen_tauschen(&self, pfad: &str, alt: &[u8], neu: &[u8]) -> Result<(), Fehler> {
        self.schritt("tauschen");
        if let Some(b) = &self.dazwischen {
            self.dateien.borrow_mut().insert(pfad.to_owned(), b.clone());
        }
        if let Some(f) = self.tauschfehler {
            return Err(f);
        }
        let mut d = self.dateien.borrow_mut();
        if d.get(pfad).map(Vec::as_slice) != Some(alt) {
            return Err(Fehler::Veraendert);
        }
        d.insert(pfad.to_owned(), neu.to_vec());
        Ok(())
    }
    fn wie_hook_lesen(&self, pfad: &str) -> Result<Vec<u8>, Fehler> {
        self.schritt("wie hook");
        if let Some(b) = &self.nachher {
            return Ok(b.clone());
        }
        self.dateien
            .borrow()
            .get(pfad)
            .cloned()
            .ok_or(Fehler::Nachpruefung)
    }
}

fn rufe(m: &Maschine) -> Ergebnis {
    ausfuehren(&[KONTO, URL], m)
}

fn rufe_mit(url: &str, m: &Maschine) -> Ergebnis {
    ausfuehren(&[KONTO, url], m)
}

fn laden(bytes: &[u8]) -> Optionen {
    Optionen::laden(bytes).expect("the reader of the hook")
}

#[test]
fn the_target_is_entered_and_read_again_as_the_hook_reads_it() {
    let m = Maschine::mit(VORGABE);
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, vec![GESETZT]);
    assert_eq!(e.strom, Strom::Stdout);
    assert_eq!(
        m.schritte(),
        vec![
            "root",
            "uid anna",
            "lesen hook",
            "lesen optionen",
            "tauschen",
            "lesen hook",
            "wie hook"
        ]
    );
    // the counter check: the reader of the hook takes the file, and the URL is a target by the comparison of stage 8
    let neu = m.datei(OPTIONEN);
    assert_eq!(String::from_utf8_lossy(&neu), ERWARTET);
    let o = laden(&neu);
    assert_eq!(o.zielrepos, vec![EINTRAG]);
    assert!(erlaubtes_ziel(&o, URL));
    for andere_schreibung in [
        "ssh://git@git.firma.example/team/produkt",
        "git@git.firma.example:team/produkt.git",
        "https://GIT.firma.example/Team/Produkt/",
    ] {
        assert!(erlaubtes_ziel(&o, andere_schreibung), "{andere_schreibung}");
    }
    assert!(!erlaubtes_ziel(
        &o,
        "https://git.firma.example/team/anderes"
    ));
}

#[test]
fn the_template_gives_the_check_value_of_the_guide() {
    assert_eq!(formate::kette::sha256_hex(VORGABE), VORGABE_PRUEFWERT);
    let neu = neuer_inhalt(VORGABE, EINTRAG).expect("form").expect("new");
    assert!(neu.byte_genau);
    assert_eq!(neu.bytes, ERWARTET.as_bytes());
    assert_eq!(formate::kette::sha256_hex(&neu.bytes), PRUEFWERT);
}

#[test]
fn a_url_the_gate_refuses_is_refused_and_nothing_is_read() {
    for url in [
        "file:///srv/git/produkt",
        "/srv/git/produkt",
        "git://git.firma.example/team/produkt",
        "https://10.0.0.1/team/produkt",
        "https://gitserver/team/produkt",
        "https://git.firma.example/",
        "https://git.firma.example/team/../produkt",
        "https://git.firma.example/team/pro dukt",
        "https://@git.firma.example/team/produkt",
        "https://git.firma.example:abc/team/produkt",
        "https://git.firma.example/team/produkt.git.git",
        "",
    ] {
        let m = Maschine::mit(b"{}\n");
        let e = rufe_mit(url, &m);
        assert_eq!(e.rc, 65, "{url}: {:?}", e.zeilen);
        assert!(e.zeilen[0].starts_with("wb.vorgabe_url:"), "{url}");
        assert!(m.schritte().is_empty(), "{url}");
        assert_eq!(m.datei(OPTIONEN), b"{}\n", "{url}");
        // the same URL is no target of the gate either
        assert!(
            normalform(url).is_none_or(|n| !eintrag_gueltig(n.als_str())),
            "{url}"
        );
    }
}

#[test]
fn the_call() {
    for a in [
        &[KONTO, URL, "x"][..],
        &[],
        &[KONTO],
        &["--konto", URL],
        &[KONTO, "--url"],
        &["", URL],
    ] {
        let m = Maschine::mit(b"{}\n");
        assert_eq!(ausfuehren(a, &m).rc, 64, "{a:?}");
        assert!(m.schritte().is_empty(), "{a:?}");
    }
    assert_eq!(
        aufruf(&[KONTO, "git@git.firma.example:team/produkt.git"]).map(|a| a.eintrag),
        Ok(EINTRAG.to_owned())
    );
}

#[test]
fn without_elevation_nothing_is_read() {
    let mut m = Maschine::mit(b"{}\n");
    m.root = Ok(false);
    let e = rufe(&m);
    assert_eq!(e.rc, 77);
    assert_eq!(m.schritte(), vec!["root"]);
    let mut m = Maschine::mit(b"{}\n");
    m.root = Err(Ende::System);
    assert_eq!(rufe(&m).rc, 70);
    assert_eq!(m.schritte(), vec!["root"]);
    assert_eq!(m.datei(OPTIONEN), b"{}\n");
}

#[test]
fn an_unknown_account_reads_nothing() {
    let mut m = Maschine::mit(b"{}\n");
    m.uid = Err(Ende::KontoUnbekannt);
    assert_eq!(rufe(&m).rc, Ende::KontoUnbekannt.rc());
    assert_eq!(m.schritte(), vec!["root", "uid anna"]);
}

#[test]
fn a_file_with_another_owner_or_mode_is_never_written() {
    for (pfad, f, rc, ende) in [
        (
            OPTIONEN.to_owned(),
            Fehler::DateiUnsicher(Datei::Optionen),
            69,
            "(optionen).",
        ),
        (
            OPTIONEN.to_owned(),
            Fehler::DateiFehlt(Datei::Optionen),
            69,
            "(optionen).",
        ),
        (
            hook_pfad(UID),
            Fehler::DateiUnsicher(Datei::Hook),
            69,
            "(hook).",
        ),
        (
            hook_pfad(UID),
            Fehler::DateiFehlt(Datei::Hook),
            69,
            "(hook).",
        ),
    ] {
        let mut m = Maschine::mit(b"{}\n");
        m.lesefehler.insert(pfad, f);
        let e = rufe(&m);
        assert_eq!(e.rc, rc, "{f:?}");
        assert!(e.zeilen[0].ends_with(ende), "{:?}", e.zeilen);
        assert!(!m.schritte().contains(&"tauschen".to_owned()), "{f:?}");
        assert_eq!(m.datei(OPTIONEN), b"{}\n");
    }
}

#[test]
fn the_rules_of_owner_and_mode() {
    // the options file: root:root, exactly 0644, a file
    assert!(genau_gut(true, 0, 0, 0o100_644, MODUS_DATEI));
    for (art, uid, gid, modus) in [
        (false, 0, 0, 0o100_644),
        (true, 1000, 0, 0o100_644),
        (true, 0, 1000, 0o100_644),
        (true, 0, 0, 0o100_664),
        (true, 0, 0, 0o100_646),
        (true, 0, 0, 0o100_600),
        (true, 0, 0, 0o100_640),
        (true, 0, 0, 0o104_644),
        (true, 0, 0, 0o101_644),
    ] {
        assert!(
            !genau_gut(art, uid, gid, modus, MODUS_DATEI),
            "{uid} {gid} {modus:o}"
        );
    }
    // its folder: root:root, exactly 0755
    assert!(genau_gut(true, 0, 0, 0o40_755, MODUS_ORDNER));
    assert!(!genau_gut(true, 0, 0, 0o40_775, MODUS_ORDNER));
    assert!(!genau_gut(true, 0, 0, 0o41_755, MODUS_ORDNER));
    assert!(!genau_gut(true, 0, 0, 0o40_700, MODUS_ORDNER));
    // the folders above and hook.json: root, not writable for group and others
    assert!(oben_gut(true, 0, 0o40_755));
    assert!(oben_gut(true, 0, 0o40_700));
    assert!(!oben_gut(true, 0, 0o40_775));
    assert!(!oben_gut(true, 0, 0o40_757));
    assert!(!oben_gut(true, 1000, 0o40_755));
    assert!(!oben_gut(false, 0, 0o40_755));
}

#[test]
fn hook_json_of_another_account_or_form_is_never_followed() {
    for roh in [
        hook_json(1001, OPTIONEN),
        hook_json(UID, "optionen.json"),
        b"{\"fassung\":1}".to_vec(),
        b"kein json".to_vec(),
    ] {
        let m = Maschine::mit(b"{}\n");
        m.dateien.borrow_mut().insert(hook_pfad(UID), roh);
        let e = rufe(&m);
        assert_eq!(e.rc, 69, "{:?}", e.zeilen);
        assert!(e.zeilen[0].starts_with("wb.vorgabe_datei_form:"));
        assert!(e.zeilen[0].ends_with("(hook)."));
        assert_eq!(m.schritte(), vec!["root", "uid anna", "lesen hook"]);
    }
}

#[test]
fn the_path_of_the_options_comes_from_hook_json_and_is_the_one_of_the_package() {
    assert_eq!(optionen_pfad(UID), OPTIONEN);
    assert_eq!(
        hook_pfad(UID),
        "/var/lib/werkbank/ausfuhrtor/1000/hook.json"
    );
    // hook.json naming another file: nothing is read or written there
    for anderer in [
        "/srv/tor/optionen.json",
        "/var/lib/werkbank/ausfuhrtor/1001/optionen.json",
        "/var/lib/werkbank/ausfuhrtor/1000/../1000/optionen.json",
    ] {
        let m = Maschine::mit(VORGABE);
        m.dateien
            .borrow_mut()
            .insert(hook_pfad(UID), hook_json(UID, anderer));
        m.dateien
            .borrow_mut()
            .insert(anderer.to_owned(), VORGABE.to_vec());
        let e = rufe(&m);
        assert_eq!(e.rc, 69, "{anderer}");
        assert!(e.zeilen[0].ends_with("(hook)."), "{anderer}");
        assert_eq!(m.schritte(), vec!["root", "uid anna", "lesen hook"]);
        assert_eq!(m.datei(anderer), VORGABE);
        assert_eq!(m.datei(OPTIONEN), VORGABE);
    }
}

#[test]
fn a_file_changed_before_the_replacement_is_not_written() {
    let mut m = Maschine::mit(b"{}\n");
    m.dazwischen = Some(b"{\"push_tor\": {}}\n".to_vec());
    let e = rufe(&m);
    assert_eq!(e.rc, 75, "{:?}", e.zeilen);
    assert!(e.zeilen[0].starts_with("wb.vorgabe_veraendert:"));
    // the file holds the state of the other writer, and nothing is read again
    assert_eq!(m.datei(OPTIONEN), b"{\"push_tor\": {}}\n");
    assert!(!m.schritte().contains(&"wie hook".to_owned()));
}

#[test]
fn a_second_writer_and_a_failed_replacement_leave_the_file() {
    for (f, rc) in [(Fehler::Belegt, 75), (Fehler::Ende(Ende::System), 70)] {
        let mut m = Maschine::mit(b"{}\n");
        m.tauschfehler = Some(f);
        assert_eq!(rufe(&m).rc, rc, "{f:?}");
        assert_eq!(m.datei(OPTIONEN), b"{}\n");
    }
}

#[test]
fn every_other_byte_of_the_file_stays() {
    for (alt, neu) in [
        // no block: it comes as the last key of the root
        (
            "{}",
            "{\"push_tor\": {\"zielrepos\": [\"git.firma.example/team/produkt\"]}}",
        ),
        (
            "{\n  \"export_tor\": {\"sperrliste\": []}\n}\n",
            "{\n  \"export_tor\": {\"sperrliste\": []}, \"push_tor\": {\"zielrepos\": [\"git.firma.example/team/produkt\"]}\n}\n",
        ),
        // a block without the list: the list comes as its last key
        (
            "{\"push_tor\": {\"gesperrte_zweige\": [\"main\"]}}",
            "{\"push_tor\": {\"gesperrte_zweige\": [\"main\"], \"zielrepos\": [\"git.firma.example/team/produkt\"]}}",
        ),
        (
            "{\"push_tor\": {}}",
            "{\"push_tor\": {\"zielrepos\": [\"git.firma.example/team/produkt\"]}}",
        ),
        // an empty list and a list with entries, with own whitespace
        (
            "{\"push_tor\": {\"zielrepos\": [ ]}}\n",
            "{\"push_tor\": {\"zielrepos\": [\"git.firma.example/team/produkt\" ]}}\n",
        ),
        (
            "{\n\t\"push_tor\": {\n\t\t\"zielrepos\": [\n\t\t\t\"github.com/firma/a\"\n\t\t],\n\t\t\"gesperrte_zweige\": []\n\t},\n\t\"export_tor\": {\"trailer_verboten\": [\"Co-authored-by\"]}\n}\n",
            "{\n\t\"push_tor\": {\n\t\t\"zielrepos\": [\n\t\t\t\"github.com/firma/a\", \"git.firma.example/team/produkt\"\n\t\t],\n\t\t\"gesperrte_zweige\": []\n\t},\n\t\"export_tor\": {\"trailer_verboten\": [\"Co-authored-by\"]}\n}\n",
        ),
    ] {
        let n = neuer_inhalt(alt.as_bytes(), EINTRAG)
            .expect("form")
            .expect("new");
        assert!(n.byte_genau, "{alt}");
        assert_eq!(String::from_utf8_lossy(&n.bytes), neu, "{alt}");
        let o = laden(&n.bytes);
        assert!(erlaubtes_ziel(&o, URL), "{alt}");
        // every other entry stays
        let vorher = laden(alt.as_bytes());
        assert_eq!(o.zielrepos.len(), vorher.zielrepos.len() + 1, "{alt}");
        assert!(
            vorher.zielrepos.iter().all(|e| o.zielrepos.contains(e)),
            "{alt}"
        );
        assert_eq!(o.gesperrte_zweige, vorher.gesperrte_zweige, "{alt}");
        assert_eq!(o.trailer_verboten, vorher.trailer_verboten, "{alt}");
    }
}

#[test]
fn a_file_without_a_unique_place_is_written_anew() {
    // a bracket inside a text of the block list gives a second place; the tree decides, so the place stays unique
    let alt = "{\"export_tor\": {\"sperrliste\": [{\"art\": \"name\", \"wert\": \"a}b\"}]}}";
    let n = neuer_inhalt(alt.as_bytes(), EINTRAG)
        .expect("form")
        .expect("new");
    assert!(n.byte_genau);
    assert!(erlaubtes_ziel(&laden(&n.bytes), URL));
    // more places than the bound (texts of the block list full of `}`): the tree is written anew, with the same content
    let eintraege = (0..20)
        .map(|i| {
            format!(
                "{{\"art\": \"name\", \"wert\": \"{}{i}\"}}",
                "}".repeat(250)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let viele = format!("{{\"export_tor\": {{\"sperrliste\": [{eintraege}]}}}}");
    assert!(viele.matches('}').count() > STELLEN_MAX);
    let n = neuer_inhalt(viele.as_bytes(), EINTRAG)
        .expect("form")
        .expect("new");
    assert!(!n.byte_genau);
    let alt_baum: Value = serde_json::from_str(&viele).expect("json");
    let neu_baum: Value = serde_json::from_slice(&n.bytes).expect("json");
    assert_eq!(neu_baum.get("export_tor"), alt_baum.get("export_tor"));
    assert!(erlaubtes_ziel(&laden(&n.bytes), URL));
    assert_eq!(
        laden(&n.bytes).sperrliste.len(),
        laden(viele.as_bytes()).sperrliste.len()
    );
    let m = Maschine::mit(viele.as_bytes());
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, vec![GESETZT, NEU_GESCHRIEBEN]);
}

#[test]
fn the_same_call_twice_writes_nothing_the_second_time() {
    let m = Maschine::mit(b"{}\n");
    assert_eq!(rufe(&m).rc, 0);
    let erst = m.datei(OPTIONEN);
    m.schritte.borrow_mut().clear();
    let e = rufe(&m);
    assert_eq!(e.rc, 0);
    assert_eq!(e.zeilen, vec![SCHON]);
    assert!(!m.schritte().contains(&"tauschen".to_owned()));
    assert!(m.schritte().contains(&"wie hook".to_owned()));
    assert_eq!(m.datei(OPTIONEN), erst);
    // another spelling of the same repository is the same entry
    let e = rufe_mit("ssh://git@GIT.firma.example:22/team/produkt", &m);
    assert_eq!(e.zeilen, vec![SCHON]);
    assert_eq!(m.datei(OPTIONEN), erst);
}

#[test]
fn an_empty_list_still_locks_when_the_call_fails() {
    // each failing step leaves `{}`, which the reader takes with no target: stage 8 finds none, and the hook refuses the push
    // (`fremde_ziele` missing in hook.json)
    let faelle: Vec<Fall> = vec![
        Box::new(|m: &mut Maschine| m.root = Ok(false)),
        Box::new(|m: &mut Maschine| m.tauschfehler = Some(Fehler::Belegt)),
        Box::new(|m: &mut Maschine| m.tauschfehler = Some(Fehler::Ende(Ende::System))),
        Box::new(|m: &mut Maschine| m.dazwischen = Some(b"{}".to_vec())),
        Box::new(|m: &mut Maschine| {
            m.lesefehler
                .insert(OPTIONEN.to_owned(), Fehler::DateiUnsicher(Datei::Optionen));
        }),
    ];
    for (i, fall) in faelle.iter().enumerate() {
        let mut m = Maschine::mit(b"{}\n");
        fall(&mut m);
        assert_ne!(rufe(&m).rc, 0, "{i}");
        let o = laden(&m.datei(OPTIONEN));
        assert!(o.zielrepos.is_empty(), "{i}");
        assert!(!erlaubtes_ziel(&o, URL), "{i}");
    }
}

#[test]
fn a_file_that_fails_the_reader_afterwards_is_70() {
    let mut m = Maschine::mit(b"{}\n");
    m.nachher = Some(b"{}\n".to_vec());
    let e = rufe(&m);
    assert_eq!(e.rc, 70);
    assert!(e.zeilen[0].starts_with("wb.vorgabe_nachpruefung:"));
    let mut m = Maschine::mit(b"{}\n");
    m.nachher = Some(b"{\"push_tor\": 1}".to_vec());
    assert_eq!(rufe(&m).rc, 70);
}

#[test]
fn an_old_file_against_the_reader_is_never_written() {
    for alt in [
        &b"{\"push_tor\": {\"zielrepo\": []}}"[..],
        b"{\"push_tor\": {\"zielrepos\": [\"Git.Firma.example/x\"]}}",
        b"{\"push_tor\": {}, \"push_tor\": {}}",
        b"[]",
        b"",
    ] {
        let m = Maschine::mit(alt);
        let e = rufe(&m);
        assert_eq!(e.rc, 69, "{:?}", e.zeilen);
        assert!(
            e.zeilen[0].starts_with("wb.vorgabe_datei_form:")
                && e.zeilen[0].contains("(optionen, et.vorgabe_ungueltig)."),
            "{:?}",
            e.zeilen
        );
        assert_eq!(m.datei(OPTIONEN), alt);
        assert!(!m.schritte().contains(&"tauschen".to_owned()));
    }
}

#[test]
fn a_full_list_is_refused_by_the_reader_and_nothing_is_written() {
    let liste = (0..64)
        .map(|i| format!("\"git.firma.example/team/r{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let alt = format!("{{\"push_tor\": {{\"zielrepos\": [{liste}]}}}}");
    let m = Maschine::mit(alt.as_bytes());
    let e = rufe(&m);
    assert_eq!(e.rc, 65, "{:?}", e.zeilen);
    assert_eq!(
        e.zeilen,
        vec![
            "wb.vorgabe_wert: Der neue Inhalt verletzt die Form des Vertrags; nichts ist geschrieben (optionen, et.vorgabe_ungueltig)."
        ]
    );
    assert_eq!(m.datei(OPTIONEN), alt.as_bytes());
}

#[test]
fn the_readers_of_the_machine() {
    let status = "Name:\twb\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n";
    assert_eq!(uid_aus_status(status, 0), Some(1000));
    assert_eq!(uid_aus_status(status, 1), Some(0));
    assert_eq!(uid_aus_status("Name:\twb\n", 1), None);
    let passwd = "root:x:0:0:root:/root:/bin/bash\nanna:x:1000:1000::/home/anna:/bin/bash\nanne:x:abc:1::/:/bin/sh\n";
    assert_eq!(uid_aus_passwd(passwd, "anna"), Some(1000));
    assert_eq!(uid_aus_passwd(passwd, "root"), Some(0));
    assert_eq!(uid_aus_passwd(passwd, "ann"), None);
    assert_eq!(uid_aus_passwd(passwd, "anne"), None);
    assert_eq!(uid_aus_passwd(passwd, "1000"), Some(1000));
    assert_eq!(uid_aus_passwd(passwd, "0"), Some(0));
    assert_eq!(uid_aus_passwd(passwd, "01000"), None);
    assert_eq!(uid_aus_passwd(passwd, "99999999999"), None);
}

#[test]
fn every_line_is_ascii_and_short() {
    let mut zeilen = vec![
        GESETZT.to_owned(),
        SCHON.to_owned(),
        NEU_GESCHRIEBEN.to_owned(),
    ];
    for f in [
        Fehler::Url,
        Fehler::DateiFehlt(Datei::Hook),
        Fehler::DateiFehlt(Datei::Optionen),
        Fehler::DateiUnsicher(Datei::Hook),
        Fehler::DateiUnsicher(Datei::Optionen),
        Fehler::DateiForm(Datei::Hook, None),
        Fehler::DateiForm(Datei::Optionen, Some("et.vorgabe_ungueltig")),
        Fehler::Wert(Some("et.vorgabe_ungueltig")),
        Fehler::Veraendert,
        Fehler::Belegt,
        Fehler::Nachpruefung,
    ] {
        let e = f.ergebnis();
        assert_eq!(e.strom, Strom::Stderr);
        assert_eq!(e.zeilen.len(), 1);
        zeilen.extend(e.zeilen);
    }
    for z in zeilen {
        assert!(z.is_ascii() && z.len() <= 200, "{z}");
        assert!(!z.contains('/'), "{z}");
    }
}
