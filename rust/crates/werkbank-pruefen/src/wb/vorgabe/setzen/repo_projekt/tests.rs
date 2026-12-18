use super::super::zielrepo::{self, hook_pfad};
use super::*;
use exporttor::code::Code;
use exporttor::eingabe::{Eingabe, Seite, Ziel};
use exporttor::entscheid::{Ergebnis as Ausgang, entscheide};
use std::cell::RefCell;
use std::collections::BTreeMap;

const UID: u32 = 1000;
const KONTO: &str = "anna";
const URL: &str = "https://git.firma.example/team/produkt.git";
const EINTRAG: &str = "git.firma.example/team/produkt";
const PROJEKT: &str = "produkt";
const OPTIONEN: &str = "/var/lib/werkbank/ausfuhrtor/1000/optionen.json";

/// The default of the package after the installation (package contract, part "Hookordner des Ausfuhrtors"), without line feed.
const VORGABE: &[u8] = b"{\"push_tor\":{\"zielrepos\":[]}}";

/// The file after `setzen zielrepo` on [`VORGABE`] (package contract, part "wb vorgabe", case ZR1).
const NACH_ZIELREPO: &str = "{\"push_tor\":{\"zielrepos\":[\"git.firma.example/team/produkt\"]}}";

/// The file after `setzen repo-projekt` on [`NACH_ZIELREPO`].
const ERWARTET: &str = "{\"push_tor\":{\"zielrepos\":[\"git.firma.example/team/produkt\"], \"repo_projekte\": {\"git.firma.example/team/produkt\": \"produkt\"}}}";

/// The check value of the guide for the team tests (package contract, part "wb vorgabe", case RP1): SHA-256 of [`ERWARTET`].
const PRUEFWERT: &str = "f13f7d776a104225e767adec560f57f5eeeae8680da08985e224ac43f64f75ee";

/// `hook.json` of the package for the uid `konto`, naming the options file `optionen`.
fn hook_json(konto: u32, optionen: &str) -> Vec<u8> {
    format!(
        r#"{{"fassung":1,"konto":"{konto}","optionen":"{optionen}","pflichten":"/var/lib/werkbank/ausfuhrtor/{konto}/pflichten.json"}}"#
    )
    .into_bytes()
}

/// A machine for the tests: the files by path, the answers set by the test, every step written down.
struct Maschine {
    root: Result<bool, Ende>,
    dateien: RefCell<BTreeMap<String, Vec<u8>>>,
    /// The end of the reading of a path, in place of its bytes.
    lesefehler: BTreeMap<String, Fehler>,
    /// The end of the replacement, in place of the write.
    tauschfehler: Option<Fehler>,
    /// Bytes another writer puts into the options file right before the replacement.
    dazwischen: Option<Vec<u8>>,
    schritte: RefCell<Vec<String>>,
}

impl Maschine {
    fn mit(optionen: &[u8]) -> Self {
        let mut dateien = BTreeMap::new();
        dateien.insert(hook_pfad(UID), hook_json(UID, OPTIONEN));
        dateien.insert(OPTIONEN.to_owned(), optionen.to_vec());
        Self {
            root: Ok(true),
            dateien: RefCell::new(dateien),
            lesefehler: BTreeMap::new(),
            tauschfehler: None,
            dazwischen: None,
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
        Ok(UID)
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
        self.dateien
            .borrow()
            .get(pfad)
            .cloned()
            .ok_or(Fehler::Nachpruefung)
    }
}

fn rufe(m: &Maschine) -> Ergebnis {
    ausfuehren(&[KONTO, URL, PROJEKT], m)
}

fn rufe_mit(url: &str, projekt: &str, m: &Maschine) -> Ergebnis {
    ausfuehren(&[KONTO, url, projekt], m)
}

fn laden(bytes: &[u8]) -> Optionen {
    Optionen::laden(bytes).expect("the reader of the hook")
}

/// The push of the person to `url` without a session: the hook takes the project from `push_tor.repo_projekte`
/// ([`projekt_von`], the same lookup as `exporttor::hook`), and the gate decides. No duty file: a push that passes stages 4 to 8
/// ends at stage 9 with `et.pflichten_ungueltig`, so that code shows that stages 4 and 8 let it pass.
fn push_ohne_sitzung(optionen: &Optionen, url: &str) -> exporttor::entscheid::Entscheid {
    let eingabe = Eingabe {
        seite: Seite::Push,
        projekt: projekt_von(optionen, url).map(str::to_owned),
        kunde: None,
        ziel: Ziel {
            url: url.to_owned(),
            zweig: Some("feature/x".to_owned()),
            hauptzweig: Some("main".to_owned()),
        },
        commits: Vec::new(),
        aenderungen: Vec::new(),
        freigabe: None,
    };
    entscheide(&eingabe, optionen, None, &[])
}

#[test]
fn the_mapping_is_entered_and_read_again_as_the_hook_reads_it() {
    let m = Maschine::mit(NACH_ZIELREPO.as_bytes());
    // before: a target repository without a project, so stage 4 refuses the push without a session
    let vorher = push_ohne_sitzung(&laden(NACH_ZIELREPO.as_bytes()), URL);
    assert_eq!(vorher.ergebnis, Ausgang::Abgelehnt);
    assert_eq!(vorher.code, Some(Code::ProjektUnbekannt));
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
    // the counter check through the reader of the gate: the map holds the project, the hook finds it for every spelling
    let neu = m.datei(OPTIONEN);
    assert_eq!(String::from_utf8_lossy(&neu), ERWARTET);
    let o = laden(&neu);
    assert_eq!(
        o.repo_projekte,
        BTreeMap::from([(EINTRAG.to_owned(), PROJEKT.to_owned())])
    );
    assert_eq!(o.zielrepos, vec![EINTRAG]);
    for schreibung in [
        URL,
        "ssh://git@git.firma.example/team/produkt",
        "git@git.firma.example:team/produkt.git",
        "https://GIT.firma.example/Team/Produkt/",
    ] {
        assert_eq!(projekt_von(&o, schreibung), Some(PROJEKT), "{schreibung}");
        // after: stage 4 and stage 8 let the push pass; stage 9 is the first that stops it here (no duty file in the test)
        let d = push_ohne_sitzung(&o, schreibung);
        assert_eq!(d.code, Some(Code::PflichtenUngueltig), "{schreibung}");
    }
    assert_eq!(
        projekt_von(&o, "https://git.firma.example/team/anderes"),
        None
    );
    // another remote has no project: stage 4 refuses it, as every push without a project while targets are listed
    assert_eq!(
        push_ohne_sitzung(&o, "https://git.firma.example/team/anderes").code,
        Some(Code::ProjektUnbekannt)
    );
}

#[test]
fn zielrepo_and_repo_projekt_one_after_the_other_open_the_push_of_the_person() {
    let m = Maschine::mit(VORGABE);
    let ohne = push_ohne_sitzung(&laden(VORGABE), URL);
    assert_eq!(ohne.ergebnis, Ausgang::NichtEingetragen);
    // the first command alone: stage 4 refuses
    assert_eq!(zielrepo::ausfuehren(&[KONTO, URL], &m).rc, 0);
    assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes());
    let halb = push_ohne_sitzung(&laden(&m.datei(OPTIONEN)), URL);
    assert_eq!(halb.code, Some(Code::ProjektUnbekannt));
    // the second command: stage 4 and stage 8 pass
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, vec![GESETZT]);
    let neu = m.datei(OPTIONEN);
    assert_eq!(neu, ERWARTET.as_bytes());
    assert_eq!(formate::kette::sha256_hex(&neu), PRUEFWERT);
    assert_eq!(neu.len(), 125);
    let d = push_ohne_sitzung(&laden(&neu), URL);
    assert_eq!(d.code, Some(Code::PflichtenUngueltig));
}

#[test]
fn a_remote_that_is_no_target_is_mapped_and_says_so() {
    let m = Maschine::mit(VORGABE);
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, vec![GESETZT, ZIEL_FEHLT]);
    let o = laden(&m.datei(OPTIONEN));
    assert_eq!(projekt_von(&o, URL), Some(PROJEKT));
    assert_eq!(o.zielrepos, Vec::<String>::new());
    // without a target repository the gate does not act for the remote; the hook refuses it as before (no `fremde_ziele`)
    assert_eq!(
        push_ohne_sitzung(&o, URL).ergebnis,
        Ausgang::NichtEingetragen
    );
    // the same call again: nothing written, the line stays
    let e = rufe(&m);
    assert_eq!(e.zeilen, vec![SCHON, ZIEL_FEHLT]);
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
        let m = Maschine::mit(NACH_ZIELREPO.as_bytes());
        let e = rufe_mit(url, PROJEKT, &m);
        assert_eq!(e.rc, 65, "{url}: {:?}", e.zeilen);
        assert!(e.zeilen[0].starts_with("wb.vorgabe_url:"), "{url}");
        assert!(m.schritte().is_empty(), "{url}");
        assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes(), "{url}");
        assert!(
            normalform(url).is_none_or(|n| !eintrag_gueltig(n.als_str())),
            "{url}"
        );
    }
}

#[test]
fn a_project_the_gate_refuses_is_refused_and_nothing_is_read() {
    let lang = "p".repeat(65);
    for projekt in [
        "",
        "Produkt",
        "-produkt",
        ".produkt",
        "_produkt",
        "pro dukt",
        "team/produkt",
        "produkt\n",
        "produkt\u{e4}",
        lang.as_str(),
    ] {
        let m = Maschine::mit(NACH_ZIELREPO.as_bytes());
        let e = rufe_mit(URL, projekt, &m);
        assert_eq!(e.rc, 65, "{projekt:?}: {:?}", e.zeilen);
        assert!(
            e.zeilen[0].starts_with("wb.vorgabe_projekt:"),
            "{projekt:?}"
        );
        assert!(m.schritte().is_empty(), "{projekt:?}");
        assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes(), "{projekt:?}");
        // the rule is the one of the reader of the gate
        assert!(!schluessel_gueltig(projekt), "{projekt:?}");
    }
    // the longest key and the other characters of the rule pass
    let p64 = "p".repeat(64);
    for projekt in ["0", "a.b_c-d", p64.as_str()] {
        assert_eq!(
            aufruf(&[KONTO, URL, projekt]).map(|a| a.projekt),
            Ok(projekt.to_owned())
        );
    }
}

#[test]
fn the_call() {
    for a in [
        &[KONTO, URL][..],
        &[KONTO, URL, PROJEKT, "x"],
        &[],
        &["--konto", URL, PROJEKT],
        &[KONTO, "--url", PROJEKT],
        &[KONTO, URL, "--projekt"],
        &["", URL, PROJEKT],
    ] {
        let m = Maschine::mit(VORGABE);
        assert_eq!(ausfuehren(a, &m).rc, 64, "{a:?}");
        assert!(m.schritte().is_empty(), "{a:?}");
    }
    assert_eq!(
        aufruf(&[KONTO, "git@git.firma.example:team/produkt.git", PROJEKT]),
        Ok(Aufruf {
            konto: KONTO.to_owned(),
            url: "git@git.firma.example:team/produkt.git".to_owned(),
            eintrag: EINTRAG.to_owned(),
            projekt: PROJEKT.to_owned(),
        })
    );
}

#[test]
fn without_elevation_nothing_is_read() {
    let mut m = Maschine::mit(NACH_ZIELREPO.as_bytes());
    m.root = Ok(false);
    assert_eq!(rufe(&m).rc, 77);
    assert_eq!(m.schritte(), vec!["root"]);
    let mut m = Maschine::mit(NACH_ZIELREPO.as_bytes());
    m.root = Err(Ende::System);
    assert_eq!(rufe(&m).rc, 70);
    assert_eq!(m.schritte(), vec!["root"]);
    assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes());
}

#[test]
fn a_file_with_another_owner_or_mode_is_never_written() {
    for (pfad, f, ende) in [
        (
            OPTIONEN.to_owned(),
            Fehler::DateiUnsicher(Datei::Optionen),
            "(optionen).",
        ),
        (
            OPTIONEN.to_owned(),
            Fehler::DateiFehlt(Datei::Optionen),
            "(optionen).",
        ),
        (
            hook_pfad(UID),
            Fehler::DateiUnsicher(Datei::Hook),
            "(hook).",
        ),
        (hook_pfad(UID), Fehler::DateiFehlt(Datei::Hook), "(hook)."),
    ] {
        let mut m = Maschine::mit(NACH_ZIELREPO.as_bytes());
        m.lesefehler.insert(pfad, f);
        let e = rufe(&m);
        assert_eq!(e.rc, 69, "{f:?}");
        assert!(e.zeilen[0].ends_with(ende), "{:?}", e.zeilen);
        assert!(!m.schritte().contains(&"tauschen".to_owned()), "{f:?}");
        assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes());
    }
    // hook.json naming another file or account: nothing is read or written there
    for roh in [
        hook_json(1001, OPTIONEN),
        hook_json(UID, "/srv/tor/optionen.json"),
    ] {
        let m = Maschine::mit(NACH_ZIELREPO.as_bytes());
        m.dateien.borrow_mut().insert(hook_pfad(UID), roh);
        let e = rufe(&m);
        assert_eq!(e.rc, 69, "{:?}", e.zeilen);
        assert!(e.zeilen[0].ends_with("(hook)."));
        assert_eq!(m.schritte(), vec!["root", "uid anna", "lesen hook"]);
    }
}

#[test]
fn a_file_changed_before_the_replacement_is_not_written() {
    let mut m = Maschine::mit(NACH_ZIELREPO.as_bytes());
    m.dazwischen = Some(VORGABE.to_vec());
    let e = rufe(&m);
    assert_eq!(e.rc, 75, "{:?}", e.zeilen);
    assert!(e.zeilen[0].starts_with("wb.vorgabe_veraendert:"));
    assert_eq!(m.datei(OPTIONEN), VORGABE);
    assert!(!m.schritte().contains(&"wie hook".to_owned()));
    for (f, rc) in [(Fehler::Belegt, 75), (Fehler::Ende(Ende::System), 70)] {
        let mut m = Maschine::mit(NACH_ZIELREPO.as_bytes());
        m.tauschfehler = Some(f);
        assert_eq!(rufe(&m).rc, rc, "{f:?}");
        assert_eq!(m.datei(OPTIONEN), NACH_ZIELREPO.as_bytes());
        // the push without a session stays refused at stage 4
        let d = push_ohne_sitzung(&laden(&m.datei(OPTIONEN)), URL);
        assert_eq!(d.code, Some(Code::ProjektUnbekannt), "{f:?}");
    }
}

#[test]
fn every_other_byte_of_the_file_stays() {
    for (alt, neu) in [
        // no block: it comes as the last key of the root
        (
            "{}",
            "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/team/produkt\": \"produkt\"}}}",
        ),
        // a block without the map: the map comes as its last key
        (
            "{\"push_tor\": {\"zielrepos\": []}}",
            "{\"push_tor\": {\"zielrepos\": [], \"repo_projekte\": {\"git.firma.example/team/produkt\": \"produkt\"}}}",
        ),
        // an empty map with own whitespace, and a map with a member, tabs and other blocks
        (
            "{\"push_tor\": {\"repo_projekte\": { }}}",
            "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/team/produkt\": \"produkt\" }}}",
        ),
        (
            "{\n\t\"push_tor\": {\n\t\t\"repo_projekte\": {\n\t\t\t\"github.com/firma/a\": \"a\"\n\t\t},\n\t\t\"zielrepos\": []\n\t},\n\t\"export_tor\": {\"trailer_verboten\": [\"Co-authored-by\"]}\n}\n",
            "{\n\t\"push_tor\": {\n\t\t\"repo_projekte\": {\n\t\t\t\"github.com/firma/a\": \"a\", \"git.firma.example/team/produkt\": \"produkt\"\n\t\t},\n\t\t\"zielrepos\": []\n\t},\n\t\"export_tor\": {\"trailer_verboten\": [\"Co-authored-by\"]}\n}\n",
        ),
    ] {
        let n = neuer_inhalt(alt.as_bytes(), EINTRAG, PROJEKT)
            .expect("form")
            .expect("new");
        assert!(n.byte_genau, "{alt}");
        assert_eq!(String::from_utf8_lossy(&n.bytes), neu, "{alt}");
        let o = laden(&n.bytes);
        assert_eq!(projekt_von(&o, URL), Some(PROJEKT), "{alt}");
        // every other member stays
        let vorher = laden(alt.as_bytes());
        assert_eq!(
            o.repo_projekte.len(),
            vorher.repo_projekte.len() + 1,
            "{alt}"
        );
        assert!(
            vorher
                .repo_projekte
                .iter()
                .all(|(k, p)| o.repo_projekte.get(k) == Some(p)),
            "{alt}"
        );
        assert_eq!(o.zielrepos, vorher.zielrepos, "{alt}");
        assert_eq!(o.gesperrte_zweige, vorher.gesperrte_zweige, "{alt}");
        assert_eq!(o.trailer_verboten, vorher.trailer_verboten, "{alt}");
    }
}

#[test]
fn the_same_call_twice_writes_nothing_the_second_time() {
    let m = Maschine::mit(NACH_ZIELREPO.as_bytes());
    assert_eq!(rufe(&m).rc, 0);
    let erst = m.datei(OPTIONEN);
    m.schritte.borrow_mut().clear();
    let e = rufe(&m);
    assert_eq!(e.rc, 0);
    assert_eq!(e.zeilen, vec![SCHON]);
    assert!(!m.schritte().contains(&"tauschen".to_owned()));
    assert!(m.schritte().contains(&"wie hook".to_owned()));
    assert_eq!(m.datei(OPTIONEN), erst);
    // another spelling of the same repository is the same key
    let e = rufe_mit("ssh://git@GIT.firma.example:22/team/produkt", PROJEKT, &m);
    assert_eq!(e.zeilen, vec![SCHON]);
    assert_eq!(m.datei(OPTIONEN), erst);
}

#[test]
fn another_project_replaces_the_value_and_names_the_old_one() {
    let alt = "{\"push_tor\": {\"zielrepos\": [\"git.firma.example/team/produkt\"], \"repo_projekte\": {\"git.firma.example/team/produkt\": \"alt\"}}}";
    let m = Maschine::mit(alt.as_bytes());
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(e.zeilen, vec![GESETZT.to_owned(), ersetzt("alt")]);
    assert_eq!(
        String::from_utf8_lossy(&m.datei(OPTIONEN)),
        alt.replace("\"alt\"", "\"produkt\"")
    );
    let o = laden(&m.datei(OPTIONEN));
    assert_eq!(o.repo_projekte.len(), 1);
    assert_eq!(projekt_von(&o, URL), Some(PROJEKT));
    // the old value is also a key elsewhere: the tree decides the place, every other byte stays
    let alt = "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/team/produkt\": \"alt\"}, \"projekte\": {\"alt\": {}}}}";
    let n = neuer_inhalt(alt.as_bytes(), EINTRAG, PROJEKT)
        .expect("form")
        .expect("new");
    assert!(n.byte_genau);
    assert_eq!(
        String::from_utf8_lossy(&n.bytes),
        "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/team/produkt\": \"produkt\"}, \"projekte\": {\"alt\": {}}}}"
    );
}

#[test]
fn a_key_equal_without_case_keeps_its_spelling_and_no_double_comes_in() {
    // the path of a key may hold upper case; the reader refuses two keys equal after ASCII lower case
    let alt = "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/Team/Produkt\": \"alt\"}}}";
    let m = Maschine::mit(alt.as_bytes());
    let e = rufe(&m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(
        e.zeilen,
        vec![GESETZT.to_owned(), ersetzt("alt"), ZIEL_FEHLT.to_owned()]
    );
    let o = laden(&m.datei(OPTIONEN));
    assert_eq!(
        o.repo_projekte,
        BTreeMap::from([(
            "git.firma.example/Team/Produkt".to_owned(),
            PROJEKT.to_owned()
        )])
    );
    assert_eq!(projekt_von(&o, URL), Some(PROJEKT));
    // with the same project in another spelling: nothing is written
    let alt =
        "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/Team/Produkt\": \"produkt\"}}}";
    assert_eq!(
        neuer_inhalt(alt.as_bytes(), EINTRAG, PROJEKT).expect("form"),
        None
    );
    // a file that holds a double already fails the reader and is never written
    let doppel = "{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/Team/Produkt\": \"a\", \"git.firma.example/team/produkt\": \"b\"}}}";
    let m = Maschine::mit(doppel.as_bytes());
    let e = rufe(&m);
    assert_eq!(e.rc, 69, "{:?}", e.zeilen);
    assert!(e.zeilen[0].contains("(optionen, et.vorgabe_ungueltig)."));
    assert_eq!(m.datei(OPTIONEN), doppel.as_bytes());
    assert!(!m.schritte().contains(&"tauschen".to_owned()));
}

#[test]
fn a_full_map_is_refused_by_the_reader_and_nothing_is_written() {
    let karte = (0..256)
        .map(|i| format!("\"git.firma.example/team/r{i}\": \"p{i}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let alt = format!("{{\"push_tor\": {{\"repo_projekte\": {{{karte}}}}}}}");
    assert_eq!(laden(alt.as_bytes()).repo_projekte.len(), 256);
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
    assert!(!m.schritte().contains(&"tauschen".to_owned()));
    // a member that is there already is still replaced in a full map
    let m = Maschine::mit(alt.as_bytes());
    let e = rufe_mit("https://git.firma.example/team/r7", "neu", &m);
    assert_eq!(e.rc, 0, "{:?}", e.zeilen);
    assert_eq!(laden(&m.datei(OPTIONEN)).repo_projekte.len(), 256);
}

#[test]
fn an_old_file_against_the_reader_is_never_written() {
    for alt in [
        &b"{\"push_tor\": {\"repo_projekt\": {}}}"[..],
        b"{\"push_tor\": {\"repo_projekte\": {\"git.firma.example/x\": \"Gross\"}}}",
        b"{\"push_tor\": {\"repo_projekte\": []}}",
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
fn every_line_is_ascii_and_short() {
    let p64 = "p".repeat(64);
    let mut zeilen = vec![
        SCHON.to_owned(),
        ZIEL_FEHLT.to_owned(),
        ersetzt(&p64),
        Fehler::Projekt.ergebnis().zeilen.concat(),
    ];
    assert_eq!(Fehler::Projekt.ergebnis().rc, 65);
    assert_eq!(Fehler::Projekt.ergebnis().strom, Strom::Stderr);
    zeilen.push(GESETZT.to_owned());
    for z in zeilen {
        assert!(z.is_ascii() && z.len() <= 200, "{z}");
        assert!(!z.contains('/'), "{z}");
    }
}
