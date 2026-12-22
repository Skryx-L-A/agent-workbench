//! Tests of part b, rights: the front matter, the rule R, the roles with their cache, the sign-in, and the HTTP client of
//! Forgejo against a scripted server on the loopback. The fakes here are shared with the tests of the write path.
#![allow(
    clippy::many_single_char_names,
    reason = "test helpers favour short, explicit code"
)]
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use datentor::person::{Leseeintrag, PersonEbene, Personen};
use datentor::{Art, Freigabe, Kunde, Route, Vorgabe};
use serde_json::{Value, json};

use super::forgejo::{Datei, Forgejo, ForgejoHttp, Repo, Tokens, base64_kodieren, base64_lesen};
use super::{
    ForgejoRaeume, cloud_boden, gruppen_von, lesen_notiz, notiz_bauen, pfad_gut, pseudonym_form,
    rolle_aus, schluessel_form, sperre_person, urteil_person,
};
use crate::schreiben::{Stelle, Stellenantwort};
use crate::typen::{Feldwert, Geheim, Verweis};
use crate::{
    Betrieb, Einheit, Fehlercode, Freigabestand, Gruppe, Hinweis, Konfig, Lage, PersonSicht,
    Rechte, Rolle, Sitzungsdaten, Startfehler, Urteil, Weise,
};

// --- shared fakes ------------------------------------------------------------------------------------------------------

pub(crate) const PS1: &str = "ps_00000000000000000000000000000a01";
pub(crate) const PS2: &str = "ps_00000000000000000000000000000a02";
pub(crate) const PS3: &str = "ps_00000000000000000000000000000a03";
pub(crate) const PS4: &str = "ps_00000000000000000000000000000a04";

fn klassen() -> Vec<String> {
    ["oeffentlich", "intern", "vertraulich", "kundendaten"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

fn route(schluessel: &str, art: Art, klasse: Option<&str>) -> Route {
    Route {
        schluessel: schluessel.to_owned(),
        art,
        klasse: klasse.map(str::to_owned),
    }
}

fn kunde(schluessel: &str, erlaubt: &[&str]) -> Kunde {
    Kunde {
        schluessel: schluessel.to_owned(),
        erlaubt: erlaubt.iter().map(|s| (*s).to_owned()).collect(),
        verboten: Vec::new(),
    }
}

/// The settings of the tests: four classes, six routes, two customers, one release of contract 3 (D11) for the cloud route
/// `cloud-k` and the customer `k-eins`, and four persons: `PS1` reads up to `kundendaten`, `PS2` is in the group `g-team`
/// (reads up to `intern`), `PS3` is in the group too but has an own entry for `oeffentlich`, `PS4` has no class.
pub(crate) fn lage() -> Lage {
    let vorgabe = Vorgabe::neu(
        klassen(),
        Some("kundendaten".to_owned()),
        vec![
            route("lokal-l", Art::Lokal, Some("kundendaten")),
            route("cloud-c", Art::Cloud, Some("vertraulich")),
            route("cloud-o", Art::Cloud, Some("oeffentlich")),
            route("cloud-k", Art::Cloud, Some("kundendaten")),
            route("lokal-n", Art::Lokal, None),
            route("lokal-m", Art::Lokal, Some("kundendaten")),
        ],
        vec![
            kunde("k-eins", &["lokal-l", "cloud-c", "cloud-k"]),
            kunde("k-zwei", &["lokal-l"]),
        ],
        vec![Freigabe {
            route: "cloud-k".to_owned(),
            kunde: "k-eins".to_owned(),
        }],
    )
    .unwrap();
    let eintrag = |ebene, wer: &str, klasse: &str| Leseeintrag {
        ebene,
        wer: wer.to_owned(),
        klasse: klasse.to_owned(),
    };
    let personen = Personen::neu(
        &vorgabe,
        vec![
            eintrag(PersonEbene::Nutzer, PS1, "kundendaten"),
            eintrag(PersonEbene::Gruppe, "g-team", "intern"),
            eintrag(PersonEbene::Nutzer, PS3, "oeffentlich"),
        ],
    )
    .unwrap();
    Lage {
        konfig: Konfig {
            betrieb: Betrieb::Werkbank,
            ursprung: "https://brain.example.test".to_owned(),
            forgejo_basis: "http://127.0.0.1:3000".to_owned(),
            forgejo_oeffentlich: "https://git.example.test".to_owned(),
            client_id: "client".to_owned(),
            client_geheimnis_datei: PathBuf::from("/nonexistent/client"),
            ereignis_geheimnis_datei: PathBuf::from("/nonexistent/ereignis"),
            stelle_kanal: PathBuf::from("/nonexistent/stelle"),
            stelle_uid: 0,
            stelle_schluessel_h1_bm: None,
            chat_routen: Vec::new(),
            rangkern: PathBuf::from("/nonexistent/rangkern"),
            stufen_ordner: PathBuf::from("/nonexistent/stufen"),
            einstellungen: PathBuf::from("/nonexistent/einstellungen"),
            protokoll_ordner: PathBuf::from("/nonexistent/protokoll"),
            socket_ordner: PathBuf::from("/nonexistent/sockets"),
            modellweg: PathBuf::from("/nonexistent/modellweg"),
            modellziele: Vec::new(),
            hinweis: Hinweis::Zahl,
            geschuetzt: Vec::new(),
        },
        vorgabe,
        personen,
        gruppen: vec![Gruppe {
            schluessel: "g-team".to_owned(),
            mitglieder: vec![PS2.to_owned(), PS3.to_owned()],
        }],
        admins: vec![PS1.to_owned()],
        sortierung: None,
        schreiben: schreibtor::Schreiben::default(),
        orte: Vec::new(),
    }
}

/// The settings of [`lage`] with the default level `intern`: a note that loses its front matter would be free for a cloud route.
pub(crate) fn lage_vorgabe_intern() -> Lage {
    let mut l = lage();
    l.vorgabe = Vorgabe::neu(
        klassen(),
        Some("intern".to_owned()),
        vec![
            route("lokal-l", Art::Lokal, Some("kundendaten")),
            route("cloud-c", Art::Cloud, Some("vertraulich")),
        ],
        vec![
            kunde("k-eins", &["lokal-l", "cloud-c"]),
            kunde("k-zwei", &["lokal-l"]),
        ],
        Vec::new(),
    )
    .unwrap();
    l
}

/// The word in every note of [`KOPF_FORMEN`] that nobody but the customer may see.
pub(crate) const KOPF_MARKE: &str = "MARKE-FREMD";

/// Notes of the customer `k-eins` whose front matter is hard to read: the name, the note, and whether it can be read.
pub(crate) const KOPF_FORMEN: [(&str, &str, bool); 6] = [
    (
        "bom",
        "\u{feff}---\ndatenklasse: intern\nkunde: k-eins\n---\nMARKE-FREMD\n",
        true,
    ),
    (
        "bom-mehrfach",
        "\u{feff}\u{feff}\r\n\u{feff}\n---\r\ndatenklasse: intern\r\nkunde: k-eins\r\n---\r\nMARKE-FREMD\r\n",
        true,
    ),
    (
        "offen",
        "---\ndatenklasse: intern\nkunde: k-eins\nMARKE-FREMD\n",
        false,
    ),
    (
        "offen-bom",
        "\u{feff}\n---\ndatenklasse: intern\nkunde: k-eins\nMARKE-FREMD\n",
        false,
    ),
    (
        "ohne-feldzeile",
        "---\nMARKE-FREMD\ndatenklasse: intern\nkunde: k-eins\n---\nText\n",
        false,
    ),
    (
        "zweiter-block-offen",
        "---\ntitle: MARKE-FREMD\n---\n---\ndatenklasse: intern\nkunde: k-eins\n",
        false,
    ),
];

/// A person as the session holds it. The groups stay empty on purpose: the rights take them from the settings.
pub(crate) fn person(pseudonym: &str) -> PersonSicht {
    PersonSicht {
        kennung: format!("k{}", &pseudonym[pseudonym.len() - 2..]),
        pseudonym: pseudonym.to_owned(),
        gruppen: Vec::new(),
        admin: false,
    }
}

/// A session with the token `tok-<kennung>`.
pub(crate) fn sitzung(pseudonym: &str) -> Sitzungsdaten {
    let p = person(pseudonym);
    Sitzungsdaten {
        token: Geheim::neu(format!("tok-{}", p.kennung)),
        auffrischen: Geheim::neu(format!("ref-{}", p.kennung)),
        person: p,
    }
}

/// A session whose access token Forgejo calls expired.
pub(crate) fn sitzung_alt(pseudonym: &str) -> Sitzungsdaten {
    let mut s = sitzung(pseudonym);
    s.token = Geheim::neu("alt".to_owned());
    s
}

/// A repository with the given `permissions`.
pub(crate) fn repo(voll: &str, permissions: &Value) -> Repo {
    Repo {
        voller_name: voll.to_owned(),
        permissions: Some(permissions.clone()),
    }
}

pub(crate) fn alles() -> Value {
    json!({"admin": true, "push": true, "pull": true})
}

pub(crate) fn schreiben_recht() -> Value {
    json!({"push": true, "pull": true})
}

pub(crate) fn lesen_recht() -> Value {
    json!({"pull": true})
}

/// Forgejo as a fake: a list of repositories, files by repository and path, and a log of what was written. The token `alt`
/// is an expired token.
pub(crate) struct FakeForgejo {
    pub(crate) repos: Mutex<Result<Vec<Repo>, Fehlercode>>,
    pub(crate) repos_tokens: Mutex<Vec<String>>,
    pub(crate) dateien: Mutex<HashMap<(String, String), Vec<u8>>>,
    pub(crate) datei_fehler: Mutex<Option<Fehlercode>>,
    pub(crate) geschrieben: Mutex<Vec<(String, Vec<Datei>, String)>>,
    pub(crate) schreibe_fehler: Mutex<Option<Fehlercode>>,
    pub(crate) auffrischen: Mutex<Result<(String, String), Fehlercode>>,
    pub(crate) auffrischen_aufrufe: Mutex<u32>,
    pub(crate) name: Mutex<Result<String, Fehlercode>>,
    pub(crate) tausche: Mutex<Result<(String, String), Fehlercode>>,
}

impl FakeForgejo {
    pub(crate) fn neu(repos: Vec<Repo>) -> Arc<Self> {
        Arc::new(Self {
            repos: Mutex::new(Ok(repos)),
            repos_tokens: Mutex::new(Vec::new()),
            dateien: Mutex::new(HashMap::new()),
            datei_fehler: Mutex::new(None),
            geschrieben: Mutex::new(Vec::new()),
            schreibe_fehler: Mutex::new(None),
            auffrischen: Mutex::new(Ok(("neu".to_owned(), "ref-neu".to_owned()))),
            auffrischen_aufrufe: Mutex::new(0),
            name: Mutex::new(Ok("Anna".to_owned())),
            tausche: Mutex::new(Ok(("zugriff".to_owned(), "auffrisch".to_owned()))),
        })
    }

    /// Puts a file into a repository.
    pub(crate) fn lege(&self, voll: &str, pfad: &str, inhalt: &str) {
        self.dateien.lock().unwrap().insert(
            (voll.to_owned(), pfad.to_owned()),
            inhalt.as_bytes().to_vec(),
        );
    }

    /// The bytes of a file.
    pub(crate) fn lies(&self, voll: &str, pfad: &str) -> Option<String> {
        self.dateien
            .lock()
            .unwrap()
            .get(&(voll.to_owned(), pfad.to_owned()))
            .map(|b| String::from_utf8(b.clone()).unwrap())
    }
}

fn tokens(zugriff: &str, auffrischen: &str) -> Tokens {
    Tokens {
        zugriff: Geheim::neu(zugriff.to_owned()),
        auffrischen: Geheim::neu(auffrischen.to_owned()),
        gueltig_s: 3600,
    }
}

impl Forgejo for Arc<FakeForgejo> {
    fn tausche(&self, _code: &str, _verifier: &str) -> Result<Tokens, Fehlercode> {
        self.tausche
            .lock()
            .unwrap()
            .clone()
            .map(|(z, a)| tokens(&z, &a))
    }

    fn auffrischen(&self, _auffrischen: &Geheim) -> Result<Tokens, Fehlercode> {
        *self.auffrischen_aufrufe.lock().unwrap() += 1;
        self.auffrischen
            .lock()
            .unwrap()
            .clone()
            .map(|(z, a)| tokens(&z, &a))
    }

    fn anmeldename(&self, token: &Geheim) -> Result<String, Fehlercode> {
        if token.offen() == "alt" {
            return Err(Fehlercode::AnmeldungAbgelaufen);
        }
        self.name.lock().unwrap().clone()
    }

    fn repos(&self, token: &Geheim) -> Result<Vec<Repo>, Fehlercode> {
        self.repos_tokens
            .lock()
            .unwrap()
            .push(token.offen().to_owned());
        if token.offen() == "alt" {
            return Err(Fehlercode::AnmeldungAbgelaufen);
        }
        self.repos.lock().unwrap().clone()
    }

    fn datei(&self, token: &Geheim, raum: &str, pfad: &str) -> Result<Option<Vec<u8>>, Fehlercode> {
        if token.offen() == "alt" {
            return Err(Fehlercode::AnmeldungAbgelaufen);
        }
        if let Some(f) = *self.datei_fehler.lock().unwrap() {
            return Err(f);
        }
        Ok(self
            .dateien
            .lock()
            .unwrap()
            .get(&(raum.to_owned(), pfad.to_owned()))
            .cloned())
    }

    fn schreibe(
        &self,
        token: &Geheim,
        raum: &str,
        dateien: &[Datei],
        nachricht: &str,
    ) -> Result<(), Fehlercode> {
        if token.offen() == "alt" {
            return Err(Fehlercode::AnmeldungAbgelaufen);
        }
        if let Some(f) = *self.schreibe_fehler.lock().unwrap() {
            return Err(f);
        }
        let mut karte = self.dateien.lock().unwrap();
        for d in dateien {
            let schluessel = (raum.to_owned(), d.pfad.clone());
            match (karte.get(&schluessel), &d.vorher_sha256) {
                (None, None) => {}
                (Some(_), None) => return Err(Fehlercode::ZielVorhanden),
                (None, Some(_)) => return Err(Fehlercode::StandVeraltet),
                (Some(alt), Some(erwartet)) => {
                    if formate::kette::sha256_hex(alt) != *erwartet {
                        return Err(Fehlercode::StandVeraltet);
                    }
                }
            }
        }
        for d in dateien {
            karte.insert((raum.to_owned(), d.pfad.clone()), d.inhalt.clone());
        }
        self.geschrieben.lock().unwrap().push((
            raum.to_owned(),
            dateien.to_vec(),
            nachricht.to_owned(),
        ));
        Ok(())
    }
}

/// The decision point as a fake.
pub(crate) struct FakeStelle {
    pub(crate) pseudonym: Mutex<Result<String, Fehlercode>>,
    pub(crate) anfragen: Mutex<Result<Stellenantwort, Fehlercode>>,
    pub(crate) anfragen_log: Mutex<Vec<(String, String, Value)>>,
    pub(crate) stand: Mutex<Result<Freigabestand, Fehlercode>>,
    pub(crate) stand_aufrufe: Mutex<u32>,
    pub(crate) einloesen: Mutex<Result<(Value, String), Fehlercode>>,
    pub(crate) einloesen_aufrufe: Mutex<u32>,
}

impl FakeStelle {
    pub(crate) fn neu() -> Arc<Self> {
        Arc::new(Self {
            pseudonym: Mutex::new(Ok(PS1.to_owned())),
            anfragen: Mutex::new(Ok(Stellenantwort::OhneFreigabe {
                entscheidend: PS1.to_owned(),
            })),
            anfragen_log: Mutex::new(Vec::new()),
            stand: Mutex::new(Ok(Freigabestand::Offen)),
            stand_aufrufe: Mutex::new(0),
            einloesen: Mutex::new(Err(Fehlercode::NichtGefunden)),
            einloesen_aufrufe: Mutex::new(0),
        })
    }
}

impl Stelle for Arc<FakeStelle> {
    fn pseudonym(&self, _kennung: &str) -> Result<String, Fehlercode> {
        self.pseudonym.lock().unwrap().clone()
    }

    fn anfragen(
        &self,
        person: &str,
        werkzeug: &str,
        argumente: &Value,
    ) -> Result<Stellenantwort, Fehlercode> {
        self.anfragen_log.lock().unwrap().push((
            person.to_owned(),
            werkzeug.to_owned(),
            argumente.clone(),
        ));
        self.anfragen.lock().unwrap().clone()
    }

    fn stand(&self, _kennung: &str) -> Result<Freigabestand, Fehlercode> {
        *self.stand_aufrufe.lock().unwrap() += 1;
        *self.stand.lock().unwrap()
    }

    fn einloesen(&self, _kennung: &str) -> Result<(Value, String), Fehlercode> {
        *self.einloesen_aufrufe.lock().unwrap() += 1;
        self.einloesen.lock().unwrap().clone()
    }
}

/// A clock the test moves.
pub(crate) struct Takt {
    basis: Instant,
    plus: Mutex<Duration>,
}

impl Takt {
    pub(crate) fn neu() -> Arc<Self> {
        Arc::new(Self {
            basis: Instant::now(),
            plus: Mutex::new(Duration::ZERO),
        })
    }

    pub(crate) fn vor(&self, d: Duration) {
        *self.plus.lock().unwrap() += d;
    }

    pub(crate) fn uhr(self: &Arc<Self>) -> Box<dyn Fn() -> Instant + Send + Sync> {
        let t = Arc::clone(self);
        Box::new(move || t.basis + *t.plus.lock().unwrap())
    }
}

pub(crate) fn raeume_mit(
    f: &Arc<FakeForgejo>,
    s: &Arc<FakeStelle>,
    takt: &Arc<Takt>,
) -> ForgejoRaeume {
    ForgejoRaeume::neu(Box::new(Arc::clone(f)), Arc::new(Arc::clone(s))).mit_uhr(takt.uhr())
}

fn einheit(raum: &str, pfad: &str, klasse: Feldwert, kunde: Feldwert) -> Einheit {
    Einheit {
        raum: raum.to_owned(),
        pfad: pfad.to_owned(),
        klasse,
        kunde,
    }
}

fn text(s: &str) -> Feldwert {
    Feldwert::Text(s.to_owned())
}

// --- the roles from `permissions` -------------------------------------------------------------------------------------

#[test]
fn only_an_explicit_true_gives_a_role() {
    assert_eq!(rolle_aus(Some(&json!({"admin": true}))), Some(Rolle::Admin));
    assert_eq!(
        rolle_aus(Some(&json!({"push": true, "pull": true}))),
        Some(Rolle::Schreiben)
    );
    assert_eq!(rolle_aus(Some(&json!({"pull": true}))), Some(Rolle::Lesen));
    assert_eq!(rolle_aus(Some(&json!({"pull": "true"}))), None);
    assert_eq!(rolle_aus(Some(&json!({"pull": 1}))), None);
    assert_eq!(rolle_aus(Some(&json!({}))), None);
    assert_eq!(rolle_aus(Some(&json!(null))), None);
    assert_eq!(rolle_aus(None), None);
}

#[test]
fn a_false_or_foreign_value_gives_no_right_and_the_highest_true_wins() {
    assert_eq!(rolle_aus(Some(&json!({"pull": false}))), None);
    assert_eq!(rolle_aus(Some(&json!({"admin": 1, "push": "true"}))), None);
    assert_eq!(
        rolle_aus(Some(&json!({"admin": null, "pull": true}))),
        Some(Rolle::Lesen)
    );
    assert_eq!(rolle_aus(Some(&json!([true]))), None);
    assert_eq!(rolle_aus(Some(&json!("admin"))), None);
    assert_eq!(
        rolle_aus(Some(&json!({"admin": true, "push": false, "pull": false}))),
        Some(Rolle::Admin)
    );
    assert_eq!(
        rolle_aus(Some(&json!({"admin": false, "push": true}))),
        Some(Rolle::Schreiben)
    );
}

#[test]
fn key_and_pseudonym_forms() {
    assert!(schluessel_form("a"));
    assert!(schluessel_form("0a._-"));
    assert!(schluessel_form(&"a".repeat(64)));
    assert!(!schluessel_form(&"a".repeat(65)));
    assert!(!schluessel_form(""));
    assert!(!schluessel_form("_a"));
    assert!(!schluessel_form("A"));
    assert!(!schluessel_form("a b"));
    assert!(pseudonym_form(PS1));
    assert!(!pseudonym_form("ps_0000"));
    assert!(!pseudonym_form(&PS1.to_uppercase()));
    assert!(!pseudonym_form("xx_00000000000000000000000000000a01"));
    assert!(!pseudonym_form("ps_g0000000000000000000000000000a01"));
    assert!(!pseudonym_form("ps_00000000000000000000000000000a011"));
}

#[test]
fn path_forms() {
    assert!(pfad_gut("a/b.md", true));
    assert!(pfad_gut("a.md", true));
    assert!(!pfad_gut("", true));
    assert!(!pfad_gut("a/b", true));
    assert!(!pfad_gut("a/.md", true));
    assert!(!pfad_gut("a/../b.md", true));
    assert!(!pfad_gut("a//b.md", true));
    assert!(!pfad_gut("/a.md", true));
    assert!(!pfad_gut("a/./b.md", true));
    assert!(!pfad_gut(".hidden/b.md", true));
    assert!(!pfad_gut("a\\b.md", true));
    assert!(!pfad_gut("a/b\u{1}.md", true));
    assert!(!pfad_gut("a/b\u{7f}.md", true));
    // C1 control characters, as in the form of the route: a successor from `abgeloest_durch` meets only this test.
    assert!(!pfad_gut("a/b\u{85}.md", true));
    assert!(!pfad_gut("a/b\u{9f}.md", true));
    assert!(!pfad_gut("a\u{80}/b.png", false));
    assert!(pfad_gut("a/b\u{a0}.md", true));
    assert!(pfad_gut(&format!("{}.md", "a".repeat(509)), true));
    assert!(!pfad_gut(&format!("{}.md", "a".repeat(510)), true));
    assert!(pfad_gut("a/bild.png", false));
    assert!(!pfad_gut("a/bild.svg", false));
    assert!(!pfad_gut("a/bild", false));
    assert!(!pfad_gut("a/../bild.png", false));
}

// --- the front matter ---------------------------------------------------------------------------------------------------

fn klasse_von(text: &str) -> Feldwert {
    lesen_notiz(text.as_bytes()).unwrap().klasse
}

fn kunde_von(text: &str) -> Feldwert {
    lesen_notiz(text.as_bytes()).unwrap().kunde
}

#[test]
fn the_class_is_read_like_the_search_reads_it() {
    assert_eq!(klasse_von("kein kopf"), Feldwert::Fehlt);
    assert_eq!(klasse_von("---\ntitle: a\n---\ntext"), Feldwert::Fehlt);
    assert_eq!(
        klasse_von("---\ndatenklasse: intern\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: \"intern\"\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: 'intern'\n---\n"),
        text("intern")
    );
    assert_eq!(klasse_von("---\ndatenklasse:\n---\n"), Feldwert::Fehlt);
    assert_eq!(klasse_von("---\ndatenklasse: null\n---\n"), Feldwert::Fehlt);
    assert_eq!(klasse_von("---\ndatenklasse: ~\n---\n"), Feldwert::Fehlt);
    assert_eq!(klasse_von("---\ndatenklasse: \"\"\n---\n"), text(""));
    assert_eq!(
        klasse_von("---\ndatenklasse: \"null\"\n---\n"),
        text("null")
    );
    assert_eq!(klasse_von("---\ndatenklasse: 5\n---\n"), Feldwert::KeinText);
    assert_eq!(
        klasse_von("---\ndatenklasse: true\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: [a]\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: {a: b}\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse:\n  - a\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: intern\n  weiter\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: 1e5\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: 0x1f\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: .inf\n---\n"),
        Feldwert::KeinText
    );
    assert_eq!(klasse_von("---\ndatenklasse: 1.5.2\n---\n"), text("1.5.2"));
    assert_eq!(klasse_von("---\ndatenklasse: 12a\n---\n"), text("12a"));
}

#[test]
fn the_last_line_and_the_last_block_win_and_a_comment_is_cut() {
    assert_eq!(
        klasse_von("---\ndatenklasse: oeffentlich\ndatenklasse: intern\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: oeffentlich\n---\n---\ndatenklasse: intern\n---\ntext"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: intern  # alt\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ndatenklasse: intern # kein Kommentar\n---\n"),
        text("intern # kein Kommentar")
    );
    assert_eq!(
        klasse_von("---\n# datenklasse: x\ndatenklasse: intern\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\r\ndatenklasse: intern\r\n---\r\ntext"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---  \ndatenklasse: intern\n---  \n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("\n\n---\ndatenklasse: intern\n---\n"),
        text("intern")
    );
}

#[test]
fn a_line_that_the_search_splits_off_is_read_too() {
    // U+2028 ends a line for the search reader: the second part is a key line of its own and, being later, wins.
    assert_eq!(
        klasse_von("---\ndatenklasse: oeffentlich\u{2028}datenklasse: intern\n---\n"),
        text("intern")
    );
    assert_eq!(
        klasse_von("---\ntitle: a\u{85}datenklasse: vertraulich\n---\n"),
        text("vertraulich")
    );
    assert_eq!(
        klasse_von("---\ntitle: a\u{b}datenklasse: vertraulich\n---\n"),
        text("vertraulich")
    );
}

#[test]
fn a_block_that_opens_a_front_matter_and_cannot_be_read_blocks() {
    // before: both were text without a class, so the default level held and the customer was lost
    assert_eq!(
        lesen_notiz(b"---\nkein Schluessel hier\n---\ndatenklasse: x\n"),
        None
    );
    assert_eq!(lesen_notiz(b"---\ndatenklasse: intern\nohne Ende"), None);
    // the text behind a good front matter must not open another one, be it a rule: a line of text before it helps
    let regel = "---\ndatenklasse: intern\n---\n\n---\nText\n";
    assert_eq!(lesen_notiz(regel.as_bytes()), None);
    let regel = "---\ndatenklasse: intern\n---\nZeile\n\n---\nText\n";
    assert_eq!(klasse_von(regel), text("intern"));
    // a closed front matter of comments has no field; whatever follows it is looked at too
    assert_eq!(
        klasse_von("---\n# datenklasse: intern\n\n---\nText\n"),
        Feldwert::Fehlt
    );
    for unlesbar in [
        "---\n---\nText\n",
        "---\n# a\n",
        "---\n# a\u{2028}kein Feld\u{2028}datenklasse: intern\n---\nText\n",
        "---\n# a\n---\n---\ndatenklasse: intern\nkunde: k-eins\n---\nText\n",
        "---\n# a\n---\n\u{feff}---\ndatenklasse: intern\n",
    ] {
        assert_eq!(lesen_notiz(unlesbar.as_bytes()), None, "{unlesbar:?}");
    }
    // a line of the same kind inside the text is text
    let n = lesen_notiz(b"Text\n---\ndatenklasse: intern\n").unwrap();
    assert_eq!(n.klasse, Feldwert::Fehlt);
}

/// One table for the reader of `braind`, the reader of the search and the reference of the contract: all decide the same.
#[test]
fn the_forms_of_a_front_matter_block_as_the_table_of_the_contract_says() {
    let datei = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/braind/kopf-formen.json"
    );
    let formen: Value =
        serde_json::from_slice(&std::fs::read(datei).expect("the table")).expect("JSON");
    let formen = formen.as_array().expect("a list");
    assert!(formen.len() >= 29, "the table is there");
    for f in formen {
        let roh = f["roh"].as_str().expect("a note");
        let gesperrt = lesen_notiz(roh.as_bytes()).is_none();
        assert_eq!(f["gesperrt"], gesperrt, "{f}");
    }
}

#[test]
fn byte_order_marks_before_the_front_matter_change_nothing() {
    for (name, roh, lesbar) in KOPF_FORMEN {
        let gelesen = lesen_notiz(roh.as_bytes());
        assert_eq!(gelesen.is_some(), lesbar, "{name}");
        if let Some(n) = gelesen {
            assert_eq!(
                (n.klasse, n.kunde),
                (text("intern"), text("k-eins")),
                "{name}"
            );
            assert_eq!(n.inhalt, "MARKE-FREMD\n", "{name}");
        }
    }
    // a byte order mark without a front matter is no front matter
    let n = lesen_notiz("\u{feff}nur Text".as_bytes()).unwrap();
    assert_eq!((n.klasse, n.kunde), (Feldwert::Fehlt, Feldwert::Fehlt));
}

#[test]
fn writing_an_old_note_sees_the_same_front_matter_as_reading_it() {
    for (name, roh, lesbar) in KOPF_FORMEN {
        let neu = notiz_bauen(Some(roh), None, "vertraulich", Some("k-zwei"));
        let erwartet = lesbar.then(|| {
            "---\ndatenklasse: \"vertraulich\"\nkunde: \"k-zwei\"\n---\nMARKE-FREMD\n".to_owned()
        });
        assert_eq!(neu, erwartet, "{name}");
    }
}

/// Reading one note (`notiz`, then R): a note of `k-eins` in the chat of `k-zwei` and on a cloud route.
#[test]
fn a_note_whose_front_matter_is_hard_to_read_is_never_free_for_another_customer_or_a_cloud_route() {
    let (f, _, _, r) = standard();
    let l = lage_vorgabe_intern();
    let s = sitzung(PS1);
    for (name, roh, lesbar) in KOPF_FORMEN {
        let pfad = format!("a/{name}.md");
        f.lege("brain/r-eins", &pfad, roh);
        let n = r.notiz(&s, "r-eins", &pfad).unwrap();
        for weise in [
            chat("lokal-l", Some("k-zwei")),
            chat("lokal-l", None),
            chat("cloud-c", None),
            chat("cloud-c", Some("k-eins")),
        ] {
            assert_ne!(
                r.pruefe(&l, &s, &n.einheit, &weise),
                Ok(Urteil::Frei),
                "{name} {weise:?}"
            );
        }
        let lesen = r.pruefe(&l, &s, &n.einheit, &Weise::Lesen);
        let erwartet = if lesbar {
            Urteil::Frei
        } else {
            Urteil::Gesperrt
        };
        assert_eq!(lesen, Ok(erwartet), "{name}");
        if !lesbar {
            assert_eq!(n.inhalt, "", "{name}");
        }
    }
}

#[test]
fn a_file_whose_companion_note_cannot_be_read_is_not_found() {
    let (f, _, _, r) = standard();
    let l = lage_vorgabe_intern();
    for (name, roh, lesbar) in KOPF_FORMEN {
        let pfad = format!("a/{name}.png");
        f.lege("brain/r-eins", &pfad, "bytes");
        f.lege("brain/r-eins", &format!("{pfad}.md"), roh);
        assert_eq!(
            r.datei(&l, &sitzung(PS1), "r-eins", &pfad).is_ok(),
            lesbar,
            "{name}"
        );
    }
}

#[test]
fn the_customer_status_and_successors_are_read() {
    assert_eq!(kunde_von("---\nkunde: k-eins\n---\n"), text("k-eins"));
    assert_eq!(
        kunde_von("---\nkunde: \"Kunde Eins\"\n---\n"),
        text("Kunde Eins")
    );
    assert_eq!(kunde_von("---\nkunde: 7\n---\n"), Feldwert::KeinText);
    assert_eq!(kunde_von("---\nkunde: [k-eins]\n---\n"), Feldwert::KeinText);
    assert_eq!(kunde_von("---\nkunde:\n---\n"), Feldwert::Fehlt);
    assert_eq!(
        kunde_von("---\ndatenklasse: intern\n---\n"),
        Feldwert::Fehlt
    );
    let n = lesen_notiz(b"---\ndatenklasse: intern\n---\nInhalt\n").unwrap();
    assert_eq!(n.status, "aktiv");
    assert_eq!(n.nachfolger, [] as [Verweis; 0]);
    assert_eq!(n.inhalt, "Inhalt\n");
    let n = lesen_notiz(
        b"---\nstatus: abgeloest\nabgeloest_durch: [{\"raum\": \"r-eins\", \"pfad\": \"a/neu.md\"}, {\"raum\": 3}]\n---\n",
    )
    .unwrap();
    assert_eq!(n.status, "abgeloest");
    assert_eq!(
        n.nachfolger,
        vec![Verweis {
            raum: "r-eins".to_owned(),
            pfad: "a/neu.md".to_owned()
        }]
    );
    let n = lesen_notiz(b"---\nstatus: 5\nabgeloest_durch: kaputt\n---\n").unwrap();
    assert_eq!(n.status, "aktiv");
    assert_eq!(n.nachfolger, [] as [Verweis; 0]);
    assert!(lesen_notiz(&[0xff, 0xfe, b'a']).is_none());
}

#[test]
fn a_note_is_built_with_the_class_and_the_customer_last() {
    assert_eq!(
        notiz_bauen(None, Some("neu"), "intern", None).unwrap(),
        "---\ndatenklasse: \"intern\"\n---\nneu"
    );
    assert_eq!(
        notiz_bauen(None, Some(""), "kundendaten", Some("k-eins")).unwrap(),
        "---\ndatenklasse: \"kundendaten\"\nkunde: \"k-eins\"\n---\n"
    );
    // an old note keeps its other lines and its text, and loses the lines of the class and the customer with what continues them
    let alt =
        "---\ntitle: Titel\ndatenklasse: oeffentlich\nkunde:\n  - a\n  - b\ntags: [x]\n---\nText\n";
    assert_eq!(
        notiz_bauen(Some(alt), None, "intern", None).unwrap(),
        "---\ntitle: Titel\ntags: [x]\ndatenklasse: \"intern\"\n---\nText\n"
    );
    assert_eq!(
        notiz_bauen(Some(alt), Some("Neu\n"), "intern", Some("k-zwei")).unwrap(),
        "---\ntitle: Titel\ntags: [x]\ndatenklasse: \"intern\"\nkunde: \"k-zwei\"\n---\nNeu\n"
    );
    // a note without front matter gets one
    assert_eq!(
        notiz_bauen(Some("nur Text"), None, "intern", None).unwrap(),
        "---\ndatenklasse: \"intern\"\n---\nnur Text"
    );
}

#[test]
fn no_other_line_can_override_the_class_of_a_new_note() {
    // a second block, a hidden line break and a repeated key all collapse into one block with the class last
    let alt = "---\ndatenklasse: oeffentlich\n---\n---\ntitle: a\u{2028}datenklasse: oeffentlich\ndatenklasse: oeffentlich\n---\nText";
    let neu = notiz_bauen(Some(alt), None, "vertraulich", None).unwrap();
    assert_eq!(
        neu,
        "---\ntitle: a\ndatenklasse: \"vertraulich\"\n---\nText"
    );
    assert_eq!(klasse_von(&neu), text("vertraulich"));
    // a text that opens a block of its own is refused, with a line break or a byte order mark before it
    for inhalt in [
        "---\ndatenklasse: oeffentlich\n---\nx",
        "\n\n---\ndatenklasse: oeffentlich\n---\nx",
        "\u{feff}---\nx: y\n---\n",
        "\r\n---\nx: y\n---\n",
    ] {
        assert_eq!(
            notiz_bauen(None, Some(inhalt), "intern", None),
            None,
            "{inhalt:?}"
        );
        assert_eq!(notiz_bauen(Some(alt), Some(inhalt), "intern", None), None);
    }
    // a rule in the middle of the text is fine
    assert!(notiz_bauen(None, Some("a\n---\nb"), "intern", None).is_some());
    // the old line ends are normalised, as the search reads them
    let neu = notiz_bauen(
        Some("---\r\ntitle: a\r\n---\r\nText\r\n"),
        None,
        "intern",
        None,
    )
    .unwrap();
    assert_eq!(neu, "---\ntitle: a\ndatenklasse: \"intern\"\n---\nText\n");
}

// --- the rule R without Forgejo -----------------------------------------------------------------------------------------

fn urteil(pseudonym: &str, klasse: Feldwert, kunde: Feldwert, weise: &Weise) -> Urteil {
    urteil_person(
        &lage(),
        &person(pseudonym),
        &einheit("r", "a.md", klasse, kunde),
        weise,
    )
}

fn chat(route: &str, kunde: Option<&str>) -> Weise {
    Weise::Chat {
        route: route.to_owned(),
        kunde: kunde.map(str::to_owned),
    }
}

#[test]
fn reading_without_a_route_follows_the_reading_class_of_the_person() {
    let l = Weise::Lesen;
    assert_eq!(
        urteil(PS1, text("kundendaten"), Feldwert::Fehlt, &l),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS1, text("oeffentlich"), Feldwert::Fehlt, &l),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, text("intern"), Feldwert::Fehlt, &l),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, text("vertraulich"), Feldwert::Fehlt, &l),
        Urteil::Gesperrt
    );
    assert_eq!(
        urteil(PS2, text("kundendaten"), Feldwert::Fehlt, &l),
        Urteil::Gesperrt
    );
    // an own entry goes before the group, also below it
    assert_eq!(
        urteil(PS3, text("oeffentlich"), Feldwert::Fehlt, &l),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS3, text("intern"), Feldwert::Fehlt, &l),
        Urteil::Gesperrt
    );
    // no reading class: nothing, not even the lowest class (P2)
    assert_eq!(
        urteil(PS4, text("oeffentlich"), Feldwert::Fehlt, &l),
        Urteil::Gesperrt
    );
    // a pseudonym that nobody knows reads nothing either
    assert_eq!(
        urteil(
            "ps_ffffffffffffffffffffffffffffffff",
            text("oeffentlich"),
            Feldwert::Fehlt,
            &l
        ),
        Urteil::Gesperrt
    );
}

#[test]
fn a_class_that_is_missing_empty_unknown_or_no_text_is_handled_fail_closed() {
    let l = Weise::Lesen;
    // missing: the default level, which is the highest class here
    assert_eq!(
        urteil(PS1, Feldwert::Fehlt, Feldwert::Fehlt, &l),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, Feldwert::Fehlt, Feldwert::Fehlt, &l),
        Urteil::Gesperrt
    );
    for k in [text(""), text("geheim"), text("Intern"), Feldwert::KeinText] {
        assert_eq!(
            urteil(PS1, k.clone(), Feldwert::Fehlt, &l),
            Urteil::Gesperrt,
            "{k:?}"
        );
        assert_eq!(
            urteil(PS1, k.clone(), Feldwert::Fehlt, &chat("lokal-l", None)),
            Urteil::Gesperrt,
            "{k:?}"
        );
    }
}

#[test]
fn a_customer_that_is_no_key_blocks_on_every_way() {
    let k = |s: &str| text(s);
    for kunde in [
        k(""),
        k("Kunde Eins"),
        k("K-EINS"),
        k("-x"),
        Feldwert::KeinText,
    ] {
        assert_eq!(
            urteil(PS1, text("oeffentlich"), kunde.clone(), &Weise::Lesen),
            Urteil::Gesperrt,
            "{kunde:?}"
        );
        assert_eq!(
            urteil(
                PS1,
                text("oeffentlich"),
                kunde.clone(),
                &chat("lokal-l", None)
            ),
            Urteil::Gesperrt,
            "{kunde:?}"
        );
    }
    // a unit of a customer keeps its own class (contract 3, addendum of 18.12.2026): the person needs that class, not the
    // highest one
    assert_eq!(
        urteil(PS1, text("oeffentlich"), k("k-eins"), &Weise::Lesen),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, text("oeffentlich"), k("k-eins"), &Weise::Lesen),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, text("vertraulich"), k("k-eins"), &Weise::Lesen),
        Urteil::Gesperrt
    );
    // reading without a model asks nothing about the customer: a key without an entry is fine for a person of the top class
    assert_eq!(
        urteil(PS1, text("oeffentlich"), k("k-unbekannt"), &Weise::Lesen),
        Urteil::Frei
    );
}

#[test]
fn in_a_chat_route_and_person_both_have_to_allow_it() {
    let lokal = chat("lokal-l", None);
    assert_eq!(
        urteil(PS1, text("vertraulich"), Feldwert::Fehlt, &lokal),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS2, text("vertraulich"), Feldwert::Fehlt, &lokal),
        Urteil::Gesperrt
    );
    assert_eq!(
        urteil(PS2, text("intern"), Feldwert::Fehlt, &lokal),
        Urteil::Frei
    );
    // the route has a lower class than the person
    let cloud_c = chat("cloud-c", None);
    assert_eq!(
        urteil(PS1, text("vertraulich"), Feldwert::Fehlt, &cloud_c),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS1, text("kundendaten"), Feldwert::Fehlt, &cloud_c),
        Urteil::Gesperrt
    );
    let cloud_o = chat("cloud-o", None);
    assert_eq!(
        urteil(PS1, text("oeffentlich"), Feldwert::Fehlt, &cloud_o),
        Urteil::Frei
    );
    assert_eq!(
        urteil(PS1, text("intern"), Feldwert::Fehlt, &cloud_o),
        Urteil::Gesperrt
    );
    // a person without a class gets nothing through any route
    assert_eq!(
        urteil(PS4, text("oeffentlich"), Feldwert::Fehlt, &lokal),
        Urteil::Gesperrt
    );
}

#[test]
fn a_route_without_a_class_an_unknown_route_and_an_empty_route_block() {
    for r in ["lokal-n", "gibt-es-nicht", ""] {
        assert_eq!(
            urteil(PS1, text("oeffentlich"), Feldwert::Fehlt, &chat(r, None)),
            Urteil::Gesperrt,
            "{r:?}"
        );
    }
}

#[test]
fn the_floor_of_the_cloud_holds_also_with_a_release_of_contract_3() {
    // The settings carry a release (D11) for `cloud-k` and `k-eins`, and the customer allows the route. Still no unit with a
    // customer and no unit of the highest class goes to a cloud route (R3).
    let cloud_k = chat("cloud-k", Some("k-eins"));
    assert_eq!(
        urteil(PS1, text("oeffentlich"), text("k-eins"), &cloud_k),
        Urteil::Gesperrt
    );
    assert_eq!(
        urteil(PS1, text("kundendaten"), Feldwert::Fehlt, &cloud_k),
        Urteil::Gesperrt
    );
    assert_eq!(
        urteil(PS1, Feldwert::Fehlt, Feldwert::Fehlt, &cloud_k),
        Urteil::Gesperrt
    );
    let cloud_c = chat("cloud-c", Some("k-eins"));
    assert_eq!(
        urteil(PS1, text("oeffentlich"), text("k-eins"), &cloud_c),
        Urteil::Gesperrt
    );
    // the classes below the highest one still go to the cloud route
    assert_eq!(
        urteil(PS1, text("vertraulich"), Feldwert::Fehlt, &cloud_k),
        Urteil::Frei
    );
    // the same unit goes to a local route that the customer allows
    let lokal = chat("lokal-l", Some("k-eins"));
    assert_eq!(
        urteil(PS1, text("oeffentlich"), text("k-eins"), &lokal),
        Urteil::Frei
    );
    // not to a local route that the customer does not list, and not to a cloud route the customer does not list
    assert_eq!(
        urteil(
            PS1,
            text("oeffentlich"),
            text("k-eins"),
            &chat("lokal-m", Some("k-eins"))
        ),
        Urteil::Gesperrt
    );
    assert_eq!(
        urteil(
            PS1,
            text("oeffentlich"),
            text("k-eins"),
            &chat("cloud-o", Some("k-eins"))
        ),
        Urteil::Gesperrt
    );
    // the second customer allows only the local route
    assert_eq!(
        urteil(
            PS1,
            text("oeffentlich"),
            text("k-zwei"),
            &chat("lokal-l", Some("k-zwei"))
        ),
        Urteil::Frei
    );
    assert_eq!(
        urteil(
            PS1,
            text("oeffentlich"),
            text("k-zwei"),
            &chat("cloud-c", Some("k-zwei"))
        ),
        Urteil::Gesperrt
    );
    // customer data of an unknown customer never go to a model
    assert_eq!(
        urteil(
            PS1,
            text("oeffentlich"),
            text("k-unbekannt"),
            &chat("lokal-l", Some("k-unbekannt"))
        ),
        Urteil::Gesperrt
    );
}

#[test]
fn the_groups_come_from_the_settings_and_not_from_the_session() {
    let mut l = lage();
    let mut p = person(PS2);
    p.gruppen = vec!["g-team".to_owned()];
    assert_eq!(gruppen_von(&l, PS2), vec!["g-team"]);
    // the session says the person is in the group; the settings do not any longer
    l.gruppen[0].mitglieder.clear();
    assert_eq!(gruppen_von(&l, PS2), [] as [&str; 0]);
    let r = ForgejoRaeume::neu(
        Box::new(FakeForgejo::neu(Vec::new())),
        Arc::new(FakeStelle::neu()),
    );
    assert_eq!(r.leseklasse(&l, &p), None);
    assert_eq!(
        urteil_person(
            &l,
            &p,
            &einheit("r", "a.md", text("oeffentlich"), Feldwert::Fehlt),
            &Weise::Lesen
        ),
        Urteil::Gesperrt
    );
    // and a person that the settings put into the group gets its class without a new sign-in
    let l = lage();
    assert_eq!(r.leseklasse(&l, &person(PS2)).as_deref(), Some("intern"));
}

#[test]
fn the_reading_class_is_the_own_entry_then_the_group_then_none() {
    let l = lage();
    let r = ForgejoRaeume::neu(
        Box::new(FakeForgejo::neu(Vec::new())),
        Arc::new(FakeStelle::neu()),
    );
    assert_eq!(
        r.leseklasse(&l, &person(PS1)).as_deref(),
        Some("kundendaten")
    );
    assert_eq!(r.leseklasse(&l, &person(PS2)).as_deref(), Some("intern"));
    assert_eq!(
        r.leseklasse(&l, &person(PS3)).as_deref(),
        Some("oeffentlich")
    );
    assert_eq!(r.leseklasse(&l, &person(PS4)), None);
    let mut leer = person(PS1);
    leer.pseudonym = String::new();
    assert_eq!(r.leseklasse(&l, &leer), None);
}

// --- the rooms, the cache and the tokens --------------------------------------------------------------------------------

fn standard() -> (Arc<FakeForgejo>, Arc<FakeStelle>, Arc<Takt>, ForgejoRaeume) {
    let f = FakeForgejo::neu(vec![
        repo("brain/r-zwei", &schreiben_recht()),
        repo("brain/r-eins", &alles()),
        repo("brain/r-lesen", &lesen_recht()),
        repo("brain/r-ohne", &json!({})),
        repo("brain/r-text", &json!({"pull": "true"})),
        Repo {
            voller_name: "brain/r-fehlt".to_owned(),
            permissions: None,
        },
        repo("brain/r-null", &Value::Null),
    ]);
    let s = FakeStelle::neu();
    let t = Takt::neu();
    let r = raeume_mit(&f, &s, &t);
    (f, s, t, r)
}

#[test]
fn the_rooms_are_the_ones_with_a_true_role_sorted_by_name() {
    let (_, _, _, r) = standard();
    let raeume = r.raeume(&sitzung(PS1)).unwrap();
    assert_eq!(
        raeume,
        vec![
            ("r-eins".to_owned(), Rolle::Admin),
            ("r-lesen".to_owned(), Rolle::Lesen),
            ("r-zwei".to_owned(), Rolle::Schreiben),
        ]
    );
    assert_eq!(
        r.rolle(&sitzung(PS1), "r-eins").unwrap(),
        Some(Rolle::Admin)
    );
    assert_eq!(r.rolle(&sitzung(PS1), "r-ohne").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "r-text").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "r-fehlt").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "r-null").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "gibt-es-nicht").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "brain/r-eins").unwrap(), None);
    assert_eq!(r.rolle(&sitzung(PS1), "").unwrap(), None);
}

#[test]
fn two_owners_with_the_same_name_make_no_room_and_a_repeated_one_has_the_lower_role() {
    let f = FakeForgejo::neu(vec![
        repo("a/gleich", &alles()),
        repo("b/gleich", &alles()),
        repo("a/doppelt", &alles()),
        repo("a/doppelt", &lesen_recht()),
        repo("a/halb", &alles()),
        repo("a/halb", &json!({})),
        repo("a/ok", &schreiben_recht()),
        repo("a/b c", &alles()),
        repo("a/..", &alles()),
    ]);
    let r = raeume_mit(&f, &FakeStelle::neu(), &Takt::neu());
    let raeume = r.raeume(&sitzung(PS1)).unwrap();
    assert_eq!(
        raeume,
        vec![
            ("doppelt".to_owned(), Rolle::Lesen),
            ("ok".to_owned(), Rolle::Schreiben),
        ]
    );
    let e = r.raum(&sitzung(PS1), "ok").unwrap().unwrap();
    assert_eq!(e.voll_name, "a/ok");
}

#[test]
fn the_roles_stay_for_60_seconds_and_a_stale_list_is_never_used() {
    let (f, _, t, r) = standard();
    let s = sitzung(PS1);
    r.raeume(&s).unwrap();
    r.rolle(&s, "r-eins").unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 1);
    t.vor(Duration::from_secs(59));
    r.rolle(&s, "r-eins").unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 1);
    t.vor(Duration::from_secs(1));
    // exactly 60 s: the list is read anew
    r.rolle(&s, "r-eins").unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 2);
    // the role went away in Forgejo: the new list says so
    *f.repos.lock().unwrap() = Ok(vec![repo("brain/r-eins", &lesen_recht())]);
    t.vor(Duration::from_secs(60));
    assert_eq!(r.rolle(&s, "r-eins").unwrap(), Some(Rolle::Lesen));
    // Forgejo is mute: inside the 60 s the list holds, after them there is an error and no old list
    *f.repos.lock().unwrap() = Err(Fehlercode::ForgejoStumm);
    assert_eq!(r.rolle(&s, "r-eins").unwrap(), Some(Rolle::Lesen));
    t.vor(Duration::from_secs(61));
    assert_eq!(r.rolle(&s, "r-eins"), Err(Fehlercode::ForgejoStumm));
    assert_eq!(r.raeume(&s), Err(Fehlercode::ForgejoStumm));
}

#[test]
fn the_cache_is_kept_per_person() {
    let (f, _, _, r) = standard();
    r.raeume(&sitzung(PS1)).unwrap();
    r.raeume(&sitzung(PS2)).unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 2);
    r.raeume(&sitzung(PS1)).unwrap();
    r.raeume(&sitzung(PS2)).unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 2);
}

#[test]
fn an_event_drops_the_held_roles() {
    let (f, _, _, r) = standard();
    let s = sitzung(PS1);
    assert_eq!(r.rolle(&s, "r-neu").unwrap(), None);
    *f.repos.lock().unwrap() = Ok(vec![repo("brain/r-neu", &schreiben_recht())]);
    // inside the 60 s the old list still holds
    assert_eq!(r.rolle(&s, "r-neu").unwrap(), None);
    r.raum_vergessen("r-neu");
    assert_eq!(r.rolle(&s, "r-neu").unwrap(), Some(Rolle::Schreiben));
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 2);
    // an event of any room drops the lists of all rooms
    r.raum_vergessen("anderer");
    r.rolle(&s, "r-neu").unwrap();
    assert_eq!(f.repos_tokens.lock().unwrap().len(), 3);
}

#[test]
fn an_expired_token_is_refreshed_once_and_the_new_one_is_kept() {
    let (f, _, _, r) = standard();
    let alt = sitzung_alt(PS1);
    assert_eq!(r.rolle(&alt, "r-eins").unwrap(), Some(Rolle::Admin));
    assert_eq!(*f.auffrischen_aufrufe.lock().unwrap(), 1);
    assert_eq!(
        *f.repos_tokens.lock().unwrap(),
        vec!["alt".to_owned(), "neu".to_owned()]
    );
    // the list is fresh; after 60 s the new token is used at once, with no second refresh
    r.raum_vergessen("x");
    assert_eq!(r.rolle(&alt, "r-eins").unwrap(), Some(Rolle::Admin));
    assert_eq!(*f.auffrischen_aufrufe.lock().unwrap(), 1);
    assert_eq!(f.repos_tokens.lock().unwrap().last().unwrap(), "neu");
    // after the end of the session nothing is kept
    r.sitzung_vergessen(&alt);
    r.rolle(&alt, "r-eins").unwrap();
    assert_eq!(*f.auffrischen_aufrufe.lock().unwrap(), 2);
}

#[test]
fn a_refresh_that_fails_ends_the_session() {
    let (f, _, _, r) = standard();
    *f.auffrischen.lock().unwrap() = Err(Fehlercode::AnmeldungAbgelaufen);
    assert_eq!(
        r.rolle(&sitzung_alt(PS1), "r-eins"),
        Err(Fehlercode::AnmeldungAbgelaufen)
    );
    *f.auffrischen.lock().unwrap() = Err(Fehlercode::ForgejoStumm);
    assert_eq!(
        r.rolle(&sitzung_alt(PS1), "r-eins"),
        Err(Fehlercode::ForgejoStumm)
    );
    // a refreshed token that Forgejo rejects again is not tried a third time
    *f.auffrischen.lock().unwrap() = Ok(("alt".to_owned(), "ref".to_owned()));
    *f.auffrischen_aufrufe.lock().unwrap() = 0;
    assert_eq!(
        r.rolle(&sitzung_alt(PS1), "r-eins"),
        Err(Fehlercode::AnmeldungAbgelaufen)
    );
    assert_eq!(*f.auffrischen_aufrufe.lock().unwrap(), 1);
}

// --- the sign-in -------------------------------------------------------------------------------------------------------

#[test]
fn the_sign_in_gives_key_pseudonym_groups_and_admin() {
    let f = FakeForgejo::neu(Vec::new());
    let s = FakeStelle::neu();
    let r = raeume_mit(&f, &s, &Takt::neu());
    let l = lage();
    // upper case is made lower case
    *f.name.lock().unwrap() = Ok("Anna.B-C_9".to_owned());
    *s.pseudonym.lock().unwrap() = Ok(PS2.to_owned());
    let d = r.anmelden(&l, "code", "verifier").unwrap();
    assert_eq!(d.person.kennung, "anna.b-c_9");
    assert_eq!(d.person.pseudonym, PS2);
    assert_eq!(d.person.gruppen, vec!["g-team".to_owned()]);
    assert!(!d.person.admin);
    assert_eq!(d.token.offen(), "zugriff");
    assert_eq!(d.auffrischen.offen(), "auffrisch");
    *s.pseudonym.lock().unwrap() = Ok(PS1.to_owned());
    let d = r.anmelden(&l, "code", "verifier").unwrap();
    assert!(d.person.admin);
    assert_eq!(d.person.gruppen, [] as [String; 0]);
}

#[test]
fn a_sign_in_name_of_the_wrong_form_is_refused_before_the_decision_point_is_asked() {
    let f = FakeForgejo::neu(Vec::new());
    let s = FakeStelle::neu();
    let r = raeume_mit(&f, &s, &Takt::neu());
    let l = lage();
    let lang = "a".repeat(65);
    for name in [
        "",
        "_anna",
        "-anna",
        ".anna",
        "anna lang",
        "anna@x",
        "annä",
        "ps_anna",
        "PS_anna",
        "ft_x",
        "eh_x",
        &lang,
    ] {
        *f.name.lock().unwrap() = Ok(name.to_owned());
        assert_eq!(
            r.anmelden(&l, "c", "v").expect_err("an error"),
            Fehlercode::KontoForm,
            "{name:?}"
        );
    }
    assert!(s.anfragen_log.lock().unwrap().is_empty());
    *f.name.lock().unwrap() = Ok("a".repeat(64));
    assert!(r.anmelden(&l, "c", "v").is_ok());
    *f.name.lock().unwrap() = Ok("ps".to_owned());
    assert!(r.anmelden(&l, "c", "v").is_ok());
}

#[test]
fn the_errors_of_the_sign_in() {
    let f = FakeForgejo::neu(Vec::new());
    let s = FakeStelle::neu();
    let r = raeume_mit(&f, &s, &Takt::neu());
    let l = lage();
    *f.tausche.lock().unwrap() = Err(Fehlercode::ForgejoFehler);
    assert_eq!(
        r.anmelden(&l, "c", "v").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    *f.tausche.lock().unwrap() = Err(Fehlercode::ForgejoStumm);
    assert_eq!(
        r.anmelden(&l, "c", "v").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    *f.tausche.lock().unwrap() = Ok(("alt".to_owned(), "r".to_owned()));
    // a token that Forgejo rejects right after the exchange is an error of Forgejo, not an expired session
    assert_eq!(
        r.anmelden(&l, "c", "v").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    *f.tausche.lock().unwrap() = Ok(("zugriff".to_owned(), "r".to_owned()));
    *f.name.lock().unwrap() = Err(Fehlercode::ForgejoStumm);
    assert_eq!(
        r.anmelden(&l, "c", "v").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    *f.name.lock().unwrap() = Ok("anna".to_owned());
    *s.pseudonym.lock().unwrap() = Err(Fehlercode::StelleStumm);
    assert_eq!(
        r.anmelden(&l, "c", "v").expect_err("an error"),
        Fehlercode::StelleStumm
    );
    // a pseudonym of the wrong form is no pseudonym; `braind` makes none itself
    for p in ["", "anna", "ps_1", &PS1.to_uppercase()] {
        *s.pseudonym.lock().unwrap() = Ok(p.to_owned());
        assert_eq!(
            r.anmelden(&l, "c", "v").expect_err("an error"),
            Fehlercode::StelleStumm,
            "{p:?}"
        );
    }
}

// --- reading a note and the rule R with Forgejo -------------------------------------------------------------------------

#[test]
fn a_note_is_read_with_the_token_of_the_person() {
    let (f, _, _, r) = standard();
    f.lege(
        "brain/r-eins",
        "a/intern.md",
        "---\ndatenklasse: intern\nkunde: k-eins\nstatus: abgeloest\n---\nInhalt",
    );
    let n = r.notiz(&sitzung(PS1), "r-eins", "a/intern.md").unwrap();
    assert_eq!(n.einheit.raum, "r-eins");
    assert_eq!(n.einheit.pfad, "a/intern.md");
    assert_eq!(n.einheit.klasse, text("intern"));
    assert_eq!(n.einheit.kunde, text("k-eins"));
    assert_eq!(n.status, "abgeloest");
    assert_eq!(n.inhalt, "Inhalt");
    assert!(n.roh.starts_with(b"---\ndatenklasse"));
}

#[test]
fn a_note_that_the_person_cannot_name_is_not_found() {
    let (f, _, _, r) = standard();
    f.lege(
        "brain/r-eins",
        "a/intern.md",
        "---\ndatenklasse: intern\n---\n",
    );
    f.lege(
        "brain/r-ohne",
        "a/intern.md",
        "---\ndatenklasse: intern\n---\n",
    );
    f.dateien.lock().unwrap().insert(
        ("brain/r-eins".to_owned(), "a/binaer.md".to_owned()),
        vec![0xff, 0xfe],
    );
    let s = sitzung(PS1);
    for (raum, pfad) in [
        ("r-eins", "a/fehlt.md"),
        ("r-ohne", "a/intern.md"),
        ("gibt-es-nicht", "a/intern.md"),
        ("brain/r-eins", "a/intern.md"),
        ("r-eins", "a/../a/intern.md"),
        ("r-eins", "a/intern"),
        ("r-eins", "a\\intern.md"),
        ("r-eins", ""),
        ("r-eins", "a/binaer.md"),
    ] {
        assert_eq!(
            r.notiz(&s, raum, pfad).expect_err("an error"),
            Fehlercode::NichtGefunden,
            "{raum} {pfad}"
        );
    }
    *f.datei_fehler.lock().unwrap() = Some(Fehlercode::ForgejoStumm);
    assert_eq!(
        r.notiz(&s, "r-eins", "a/intern.md").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
}

#[test]
fn the_rule_r_needs_the_room_first_and_binds_a_chat_to_its_customer() {
    let (_, _, _, r) = standard();
    let l = lage();
    let s = sitzung(PS1);
    let e = |raum: &str, klasse: Feldwert, kunde: Feldwert| einheit(raum, "a.md", klasse, kunde);
    // R1: no role, no unit; it does not count as blocked
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-ohne", text("oeffentlich"), Feldwert::Fehlt),
            &Weise::Lesen
        )
        .unwrap(),
        Urteil::Unsichtbar
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("gibt-es-nicht", text("oeffentlich"), Feldwert::Fehlt),
            &chat("lokal-l", None)
        )
        .unwrap(),
        Urteil::Unsichtbar
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), Feldwert::Fehlt),
            &Weise::Lesen
        )
        .unwrap(),
        Urteil::Frei
    );
    // R2 blocks: counted
    let schwach = sitzung(PS2);
    assert_eq!(
        r.pruefe(
            &l,
            &schwach,
            &e("r-eins", text("vertraulich"), Feldwert::Fehlt),
            &Weise::Lesen
        )
        .unwrap(),
        Urteil::Gesperrt
    );
    // a chat of the customer `k-eins` never sees a unit of `k-zwei`, nor any unit of a customer when it has none
    let eins = chat("lokal-l", Some("k-eins"));
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), text("k-zwei")),
            &eins
        )
        .unwrap(),
        Urteil::Unsichtbar
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), text("k-eins")),
            &eins
        )
        .unwrap(),
        Urteil::Frei
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), text("k-eins")),
            &chat("lokal-l", None)
        )
        .unwrap(),
        Urteil::Unsichtbar
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), text("Kunde Zwei")),
            &eins
        )
        .unwrap(),
        Urteil::Unsichtbar
    );
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), Feldwert::Fehlt),
            &eins
        )
        .unwrap(),
        Urteil::Frei
    );
    // the binding to a customer hangs on the room, not on the reading class (person contract, section 11): the same person,
    // who reads up to `intern`, sees `intern` content of `k-eins` in a room where it has a role, and nothing of it in a room
    // without a role; the reading class (P3) alone would let it through
    for (raum, soll) in [("r-eins", Urteil::Frei), ("r-ohne", Urteil::Unsichtbar)] {
        assert_eq!(
            r.pruefe(
                &l,
                &schwach,
                &e(raum, text("intern"), text("k-eins")),
                &Weise::Lesen
            )
            .unwrap(),
            soll,
            "{raum}"
        );
    }
    // reading without a model is not bound to a customer
    assert_eq!(
        r.pruefe(
            &l,
            &s,
            &e("r-eins", text("oeffentlich"), text("k-zwei")),
            &Weise::Lesen
        )
        .unwrap(),
        Urteil::Frei
    );
}

#[test]
fn the_rule_r_is_an_error_when_forgejo_is_mute_and_never_a_permission() {
    let (f, _, _, r) = standard();
    *f.repos.lock().unwrap() = Err(Fehlercode::ForgejoStumm);
    let u = r.pruefe(
        &lage(),
        &sitzung(PS1),
        &einheit("r-eins", "a.md", text("oeffentlich"), Feldwert::Fehlt),
        &Weise::Lesen,
    );
    assert_eq!(u, Err(Fehlercode::ForgejoStumm));
}

// --- Base64 and the encodings ---------------------------------------------------------------------------------------------

#[test]
fn base64_round_trips_and_reads_line_breaks() {
    for (roh, text) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64_kodieren(roh.as_bytes()), text);
        assert_eq!(base64_lesen(text).unwrap(), roh.as_bytes());
    }
    assert_eq!(base64_lesen("Zm9v\nYmFy\r\n").unwrap(), b"foobar");
    let alle: Vec<u8> = (0..=255).collect();
    assert_eq!(base64_lesen(&base64_kodieren(&alle)).unwrap(), alle);
    assert!(base64_lesen("Zm9v*").is_none());
    assert!(base64_lesen("Zg==Zg==").is_none());
    assert!(base64_lesen("Z===").is_none());
}

// --- the HTTP client against a scripted server ----------------------------------------------------------------------------

/// A server on the loopback that answers the n-th connection with the n-th scripted answer and logs the requests.
struct Skript {
    basis: String,
    log: Arc<Mutex<Vec<String>>>,
    faden: Option<JoinHandle<()>>,
}

fn anfrage_lesen(s: &mut TcpStream) -> String {
    let mut buf: Vec<u8> = Vec::new();
    let mut stueck = [0u8; 4096];
    loop {
        let n = s.read(&mut stueck).unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&stueck[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let kopf = String::from_utf8_lossy(&buf[..p]).to_lowercase();
            let laenge = kopf
                .lines()
                .find_map(|z| z.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if buf.len() >= p + 4 + laenge {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

impl Skript {
    fn neu(antworten: Vec<Vec<u8>>) -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let port = l.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let log2 = Arc::clone(&log);
        let faden = std::thread::spawn(move || {
            let ende = Instant::now() + Duration::from_secs(10);
            for antwort in antworten {
                let mut s = loop {
                    match l.accept() {
                        Ok((s, _)) => break s,
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            if Instant::now() > ende {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                };
                s.set_nonblocking(false).unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                let a = anfrage_lesen(&mut s);
                log2.lock().unwrap().push(a);
                let _ = s.write_all(&antwort);
                let _ = s.shutdown(Shutdown::Both);
            }
        });
        Self {
            basis: format!("http://127.0.0.1:{port}"),
            log,
            faden: Some(faden),
        }
    }

    fn client(&self) -> ForgejoHttp {
        ForgejoHttp::neu(
            &self.basis,
            "client-1",
            Geheim::neu("geheimnis".to_owned()),
            "https://brain.example.test/anmelden/rueckruf",
        )
        .unwrap()
        .mit_frist(Duration::from_secs(5))
    }

    fn fertig(mut self) -> Vec<String> {
        if let Some(f) = self.faden.take() {
            f.join().unwrap();
        }
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

fn antwort(status: u16, koerper: &[u8]) -> Vec<u8> {
    let mut a = format!(
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        koerper.len()
    )
    .into_bytes();
    a.extend_from_slice(koerper);
    a
}

fn antwort_chunked(status: u16, teile: &[&str]) -> Vec<u8> {
    let mut a =
        format!("HTTP/1.1 {status} X\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
            .into_bytes();
    for t in teile {
        a.extend_from_slice(format!("{:x}\r\n{t}\r\n", t.len()).as_bytes());
    }
    a.extend_from_slice(b"0\r\n\r\n");
    a
}

fn tok(s: &str) -> Geheim {
    Geheim::neu(s.to_owned())
}

#[test]
fn the_client_takes_only_a_loopback_base() {
    let g = || Geheim::neu("g".to_owned());
    assert!(ForgejoHttp::neu("http://127.0.0.1:3000", "c", g(), "r").is_some());
    assert!(ForgejoHttp::neu("http://127.0.0.1:3000/", "c", g(), "r").is_some());
    assert!(ForgejoHttp::neu("http://[::1]:3000", "c", g(), "r").is_some());
    for basis in [
        "https://127.0.0.1:3000",
        "http://127.0.0.1",
        "http://127.0.0.1:0",
        "http://127.0.0.1:99999",
        "http://localhost:3000",
        "http://10.0.0.1:3000",
        "http://127.0.0.1.evil.test:3000",
        "http://user@127.0.0.1:3000",
        "127.0.0.1:3000",
        "",
    ] {
        assert!(ForgejoHttp::neu(basis, "c", g(), "r").is_none(), "{basis}");
    }
    assert!(ForgejoHttp::neu("http://127.0.0.1:3000", "", g(), "r").is_none());
}

/// A chunk size from the server near `usize::MAX` is a form error of the answer, never an overflow in the sum or the cut.
#[test]
fn a_chunk_size_near_the_end_of_the_range_is_a_forgejo_error() {
    for groesse in ["ffffffffffffffff", "fffffffffffffffe", "8000000000000000"] {
        let roh = format!(
            "HTTP/1.1 200 X\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n2\r\n[]\r\n{groesse}\r\nab\r\n0\r\n\r\n"
        );
        let s = Skript::neu(vec![roh.into_bytes()]);
        let ergebnis = s.client().repos(&tok("tok-a"));
        let _ = s.fertig();
        assert_eq!(ergebnis.err(), Some(Fehlercode::ForgejoFehler), "{groesse}");
    }
}

#[test]
fn the_list_of_repositories_is_read_page_by_page_with_the_token() {
    let seite1 = json!([
        {"full_name": "brain/r-eins", "permissions": {"admin": true, "push": true, "pull": true}},
        {"full_name": "brain/r-zwei"},
        {"name": "ohne-full-name"}
    ]);
    let seite2 = json!([{"full_name": "brain/r-drei", "permissions": {"pull": "true"}}]);
    let s = Skript::neu(vec![
        antwort(200, seite1.to_string().as_bytes()),
        antwort_chunked(200, &[&seite2.to_string()[..10], &seite2.to_string()[10..]]),
        antwort(200, b"[]"),
    ]);
    let repos = s.client().repos(&tok("tok-a")).unwrap();
    let log = s.fertig();
    assert_eq!(repos.len(), 3);
    assert_eq!(repos[0].voller_name, "brain/r-eins");
    assert_eq!(rolle_aus(repos[0].permissions.as_ref()), Some(Rolle::Admin));
    assert_eq!(repos[1].permissions, None);
    assert_eq!(rolle_aus(repos[2].permissions.as_ref()), None);
    assert_eq!(log.len(), 3);
    assert!(log[0].starts_with("GET /api/v1/user/repos?page=1&limit=50 HTTP/1.1\r\n"));
    assert!(log[1].starts_with("GET /api/v1/user/repos?page=2&limit=50 HTTP/1.1\r\n"));
    assert!(log[0].contains("Authorization: Bearer tok-a\r\n"));
    assert!(log[0].contains("Connection: close\r\n"));
    assert!(log[0].contains("Host: 127.0.0.1:"));
}

#[test]
fn the_client_maps_the_statuses() {
    let c = |status: u16, koerper: &[u8]| {
        let s = Skript::neu(vec![antwort(status, koerper)]);
        let r = s.client().repos(&tok("t"));
        s.fertig();
        r
    };
    assert_eq!(
        c(401, b"{}").expect_err("an error"),
        Fehlercode::AnmeldungAbgelaufen
    );
    assert_eq!(
        c(500, b"{}").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    assert_eq!(
        c(503, b"{}").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    assert_eq!(
        c(403, b"{}").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    assert_eq!(
        c(404, b"{}").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    assert_eq!(
        c(200, b"kein json").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    assert_eq!(
        c(200, b"{}").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
}

#[test]
fn a_mute_forgejo_and_a_bad_token_form_are_errors_without_a_connection_to_the_wrong_place() {
    let c = ForgejoHttp::neu("http://127.0.0.1:1", "c", Geheim::neu("g".to_owned()), "r")
        .unwrap()
        .mit_frist(Duration::from_secs(2));
    assert_eq!(
        c.repos(&tok("t")).expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    // a token that would end the header is refused before anything is sent
    for t in ["a\r\nX: y", "a b", "", "ä"] {
        assert_eq!(
            c.repos(&tok(t)).expect_err("an error"),
            Fehlercode::AnmeldungAbgelaufen,
            "{t:?}"
        );
    }
}

#[test]
fn a_file_is_read_raw_a_missing_one_is_none_and_a_forbidden_one_is_not_found() {
    let s = Skript::neu(vec![
        antwort(200, b"---\nx: y\n---\n\xc3\xa4"),
        antwort(404, b"{}"),
        antwort(403, b"{}"),
        antwort(401, b"{}"),
        antwort(502, b"{}"),
    ]);
    let c = s.client();
    let t = tok("t");
    assert_eq!(
        c.datei(&t, "brain/r-eins", "a b/ä.md").unwrap().unwrap(),
        b"---\nx: y\n---\n\xc3\xa4"
    );
    assert_eq!(c.datei(&t, "brain/r-eins", "a.md").unwrap(), None);
    assert_eq!(
        c.datei(&t, "brain/r-eins", "a.md").expect_err("an error"),
        Fehlercode::NichtGefunden
    );
    assert_eq!(
        c.datei(&t, "brain/r-eins", "a.md").expect_err("an error"),
        Fehlercode::AnmeldungAbgelaufen
    );
    assert_eq!(
        c.datei(&t, "brain/r-eins", "a.md").expect_err("an error"),
        Fehlercode::ForgejoStumm
    );
    let log = s.fertig();
    assert!(log[0].starts_with("GET /api/v1/repos/brain/r-eins/raw/a%20b/%C3%A4.md HTTP/1.1\r\n"));
    // a repository name that is not owner and name is refused, without a connection
    let c2 = ForgejoHttp::neu("http://127.0.0.1:1", "c", Geheim::neu("g".to_owned()), "r").unwrap();
    for raum in ["r-eins", "a/b/c", "a/..", "../b", "a/b c", "/b", "a/"] {
        assert_eq!(
            c2.datei(&t, raum, "a.md").expect_err("an error"),
            Fehlercode::ForgejoFehler,
            "{raum}"
        );
    }
}

#[test]
fn the_exchange_of_the_code_and_the_refresh_send_the_form_and_read_the_tokens() {
    let ok = json!({"access_token": "zugriff-1", "refresh_token": "auffrisch-1", "expires_in": 3600, "token_type": "bearer"});
    let s = Skript::neu(vec![
        antwort(200, ok.to_string().as_bytes()),
        antwort(200, ok.to_string().as_bytes()),
        antwort(400, b"{}"),
        antwort(400, b"{}"),
        antwort(200, b"{\"access_token\": \"a b\"}"),
    ]);
    let c = s.client();
    let t = c.tausche("c&d=e", "ver ifier").unwrap();
    assert_eq!(t.zugriff.offen(), "zugriff-1");
    assert_eq!(t.auffrischen.offen(), "auffrisch-1");
    assert_eq!(t.gueltig_s, 3600);
    let t = c.auffrischen(&tok("alt-refresh")).unwrap();
    assert_eq!(t.zugriff.offen(), "zugriff-1");
    assert_eq!(
        c.tausche("c", "v").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    assert_eq!(
        c.auffrischen(&tok("r")).expect_err("an error"),
        Fehlercode::AnmeldungAbgelaufen
    );
    assert_eq!(
        c.tausche("c", "v").expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    let log = s.fertig();
    assert!(log[0].starts_with("POST /login/oauth/access_token HTTP/1.1\r\n"));
    assert!(log[0].contains("Content-Type: application/x-www-form-urlencoded\r\n"));
    assert!(log[0].ends_with(
        "grant_type=authorization_code&client_id=client-1&client_secret=geheimnis&code=c%26d%3De&code_verifier=ver%20ifier&redirect_uri=https%3A%2F%2Fbrain.example.test%2Fanmelden%2Frueckruf"
    ));
    assert!(log[1].ends_with("grant_type=refresh_token&client_id=client-1&client_secret=geheimnis&refresh_token=alt-refresh"));
    // the token is not sent as a bearer in the exchange
    assert!(!log[0].contains("Authorization"));
}

#[test]
fn the_sign_in_name_is_read_from_the_user() {
    let s = Skript::neu(vec![
        antwort(200, br#"{"login": "Anna", "id": 3}"#),
        antwort(200, b"{\"id\": 3}"),
    ]);
    let c = s.client();
    assert_eq!(c.anmeldename(&tok("t")).unwrap(), "Anna");
    assert_eq!(
        c.anmeldename(&tok("t")).expect_err("an error"),
        Fehlercode::ForgejoFehler
    );
    let log = s.fertig();
    assert!(log[0].starts_with("GET /api/v1/user HTTP/1.1\r\n"));
}

#[test]
fn a_new_file_is_created_and_an_old_one_is_changed_only_from_the_state_the_person_saw() {
    let alt = b"---\ndatenklasse: \"intern\"\n---\nalt";
    let alt_sha = formate::kette::sha256_hex(alt);
    let datei_json = json!({"sha": "blob-1", "content": base64_kodieren(alt), "encoding": "base64", "type": "file"});
    let s = Skript::neu(vec![
        // create: the file is missing, then the commit
        antwort(404, b"{}"),
        antwort(201, b"{}"),
        // update: the file is there with the state the person saw, then the commit
        antwort(200, datei_json.to_string().as_bytes()),
        antwort(201, b"{}"),
        // update with another state
        antwort(200, datei_json.to_string().as_bytes()),
        // create over a file that exists
        antwort(200, datei_json.to_string().as_bytes()),
        // update of a file that is gone
        antwort(404, b"{}"),
        // the commit says the blob is stale
        antwort(200, datei_json.to_string().as_bytes()),
        antwort(409, b"{}"),
        // no right
        antwort(404, b"{}"),
        antwort(403, b"{}"),
    ]);
    let c = s.client();
    let t = tok("t");
    let neu = |pfad: &str, vorher: Option<&str>| Datei {
        pfad: pfad.to_owned(),
        inhalt: b"neu".to_vec(),
        vorher_sha256: vorher.map(str::to_owned),
    };
    c.schreibe(
        &t,
        "brain/r-eins",
        &[neu("a/neu.md", None)],
        "anlegen a/neu.md",
    )
    .unwrap();
    c.schreibe(
        &t,
        "brain/r-eins",
        &[neu("a/alt.md", Some(&alt_sha))],
        "aendern a/alt.md",
    )
    .unwrap();
    let falsch = "0".repeat(64);
    assert_eq!(
        c.schreibe(&t, "brain/r-eins", &[neu("a/alt.md", Some(&falsch))], "m")
            .expect_err("an error"),
        Fehlercode::StandVeraltet
    );
    assert_eq!(
        c.schreibe(&t, "brain/r-eins", &[neu("a/alt.md", None)], "m")
            .expect_err("an error"),
        Fehlercode::ZielVorhanden
    );
    assert_eq!(
        c.schreibe(&t, "brain/r-eins", &[neu("a/alt.md", Some(&alt_sha))], "m")
            .expect_err("an error"),
        Fehlercode::StandVeraltet
    );
    assert_eq!(
        c.schreibe(&t, "brain/r-eins", &[neu("a/alt.md", Some(&alt_sha))], "m")
            .expect_err("an error"),
        Fehlercode::StandVeraltet
    );
    assert_eq!(
        c.schreibe(&t, "brain/r-eins", &[neu("a/neu.md", None)], "m")
            .expect_err("an error"),
        Fehlercode::SchreibrechtFehlt
    );
    let log = s.fertig();
    assert!(log[0].starts_with("GET /api/v1/repos/brain/r-eins/contents/a/neu.md HTTP/1.1\r\n"));
    assert!(log[1].starts_with("POST /api/v1/repos/brain/r-eins/contents HTTP/1.1\r\n"));
    let body = |i: usize| -> Value {
        let a = &log[i];
        serde_json::from_str(&a[a.find("\r\n\r\n").unwrap() + 4..]).unwrap()
    };
    assert_eq!(
        body(1),
        json!({"message": "anlegen a/neu.md", "files": [{"operation": "create", "path": "a/neu.md", "content": "bmV1"}]})
    );
    assert_eq!(
        body(3),
        json!({"message": "aendern a/alt.md", "files": [{"operation": "update", "path": "a/alt.md", "content": "bmV1", "sha": "blob-1"}]})
    );
}

#[test]
fn several_files_go_into_one_commit() {
    let s = Skript::neu(vec![
        antwort(404, b"{}"),
        antwort(404, b"{}"),
        antwort(201, b"{}"),
    ]);
    let c = s.client();
    let d = |pfad: &str, inhalt: &[u8]| Datei {
        pfad: pfad.to_owned(),
        inhalt: inhalt.to_vec(),
        vorher_sha256: None,
    };
    c.schreibe(
        &tok("t"),
        "brain/r-eins",
        &[d("a/bild.png", b"\x89PNG"), d("a/bild.png.md", b"x")],
        "hochladen",
    )
    .unwrap();
    let log = s.fertig();
    assert_eq!(log.len(), 3);
    let a = &log[2];
    let v: Value = serde_json::from_str(&a[a.find("\r\n\r\n").unwrap() + 4..]).unwrap();
    assert_eq!(v["files"].as_array().unwrap().len(), 2);
    assert_eq!(v["files"][0]["path"], "a/bild.png");
    assert_eq!(v["files"][1]["path"], "a/bild.png.md");
}

// --- the reason of a block and the files ------------------------------------------------------------------------------------

#[test]
fn the_reason_of_a_block_is_the_code_of_the_gate() {
    let l = lage();
    let grund = |pseudonym: &str, klasse: Feldwert, kunde: Feldwert, weise: &Weise| {
        sperre_person(
            &l,
            &person(pseudonym),
            &einheit("r", "a.md", klasse, kunde),
            weise,
        )
    };
    assert_eq!(
        grund(PS1, text("oeffentlich"), Feldwert::Fehlt, &Weise::Lesen),
        None
    );
    assert_eq!(
        grund(PS2, text("vertraulich"), Feldwert::Fehlt, &Weise::Lesen),
        Some("klasse-ueber-person")
    );
    assert_eq!(
        grund(PS4, text("oeffentlich"), Feldwert::Fehlt, &Weise::Lesen),
        Some("person-ohne-leseklasse")
    );
    assert_eq!(
        grund(PS1, text("geheim"), Feldwert::Fehlt, &Weise::Lesen),
        Some("einheit-ohne-klasse")
    );
    assert_eq!(
        grund(
            PS1,
            Feldwert::KeinText,
            Feldwert::Fehlt,
            &chat("lokal-l", None)
        ),
        Some("einheit-ohne-klasse")
    );
    assert_eq!(
        grund(PS1, text("oeffentlich"), text("K-EINS"), &Weise::Lesen),
        Some("kunde-ohne-eintrag")
    );
    assert_eq!(
        grund(
            PS1,
            text("oeffentlich"),
            text("k-eins"),
            &chat("cloud-k", Some("k-eins"))
        ),
        Some("kundendaten-an-cloud")
    );
    assert_eq!(
        grund(
            PS1,
            text("oeffentlich"),
            text("k-eins"),
            &chat("cloud-c", Some("k-eins"))
        ),
        Some("kundendaten-an-cloud")
    );
    assert_eq!(
        grund(
            PS1,
            text("oeffentlich"),
            text("k-eins"),
            &chat("lokal-m", Some("k-eins"))
        ),
        Some("route-fuer-kunde-nicht-erlaubt")
    );
    assert_eq!(
        grund(
            PS1,
            text("oeffentlich"),
            Feldwert::Fehlt,
            &chat("gibt-es-nicht", None)
        ),
        Some("route-ohne-klasse")
    );
    assert_eq!(
        grund(PS1, text("oeffentlich"), Feldwert::Fehlt, &chat("", None)),
        Some("route-fehlt")
    );
}

#[test]
fn the_reason_through_the_rights_names_only_what_is_blocked() {
    let (_, _, _, r) = standard();
    let l = lage();
    let s = sitzung(PS2);
    let grund = |raum: &str, klasse: Feldwert, weise: &Weise| {
        r.sperrgrund(
            &l,
            &s,
            &einheit(raum, "a.md", klasse, Feldwert::Fehlt),
            weise,
        )
    };
    assert_eq!(grund("r-eins", text("intern"), &Weise::Lesen), Ok(None));
    assert_eq!(
        grund("r-eins", text("vertraulich"), &Weise::Lesen),
        Ok(Some("klasse-ueber-person".to_owned()))
    );
    // a room without a role and a unit of another customer room do not exist: no reason
    assert_eq!(
        grund("r-ohne", text("vertraulich"), &Weise::Lesen),
        Ok(None)
    );
    let eins = chat("lokal-l", Some("k-eins"));
    let fremd = einheit("r-eins", "a.md", text("intern"), text("k-zwei"));
    assert_eq!(r.sperrgrund(&l, &s, &fremd, &eins), Ok(None));
    assert_eq!(r.pruefe(&l, &s, &fremd, &eins), Ok(Urteil::Unsichtbar));
}

#[test]
fn a_file_is_read_by_the_class_of_its_companion_note() {
    let (f, _, _, r) = standard();
    let l = lage();
    let png = "\u{89}PNG-bytes";
    f.lege("brain/r-eins", "a/offen.png", png);
    f.lege(
        "brain/r-eins",
        "a/offen.png.md",
        "---\ndatenklasse: \"intern\"\n---\n",
    );
    f.lege("brain/r-eins", "a/zu.png", png);
    f.lege(
        "brain/r-eins",
        "a/zu.png.md",
        "---\ndatenklasse: \"vertraulich\"\n---\n",
    );
    f.lege("brain/r-eins", "a/ohne.png", png);
    f.lege("brain/r-eins", "a/kunde.png", png);
    f.lege(
        "brain/r-eins",
        "a/kunde.png.md",
        "---\ndatenklasse: \"oeffentlich\"\nkunde: \"k-eins\"\n---\n",
    );
    f.lege("brain/r-eins", "a/kaputt.png", png);
    f.lege(
        "brain/r-eins",
        "a/kaputt.png.md",
        "---\ndatenklasse: [intern]\n---\n",
    );
    f.lege("brain/r-ohne", "a/offen.png", png);
    f.lege(
        "brain/r-ohne",
        "a/offen.png.md",
        "---\ndatenklasse: \"intern\"\n---\n",
    );
    let datei = |s: &Sitzungsdaten, raum: &str, pfad: &str| r.datei(&l, s, raum, pfad);
    let stark = sitzung(PS1);
    let schwach = sitzung(PS2);
    assert_eq!(
        datei(&schwach, "r-eins", "a/offen.png").unwrap(),
        png.as_bytes()
    );
    assert_eq!(datei(&stark, "r-eins", "a/zu.png").unwrap(), png.as_bytes());
    assert_eq!(
        datei(&schwach, "r-eins", "a/zu.png"),
        Err(Fehlercode::NichtGefunden)
    );
    // without a companion note the file has the default level, which is the highest class here
    assert_eq!(
        datei(&stark, "r-eins", "a/ohne.png").unwrap(),
        png.as_bytes()
    );
    assert_eq!(
        datei(&schwach, "r-eins", "a/ohne.png"),
        Err(Fehlercode::NichtGefunden)
    );
    // a customer does not raise the class (R2 with the own class, addendum of 18.12.2026; before: the highest class, and
    // the weaker person got `NichtGefunden`): the file of class `oeffentlich` is read with a role in the room
    assert_eq!(
        datei(&stark, "r-eins", "a/kunde.png").unwrap(),
        png.as_bytes()
    );
    assert_eq!(
        datei(&schwach, "r-eins", "a/kunde.png").unwrap(),
        png.as_bytes()
    );
    // a class that is no text blocks
    assert_eq!(
        datei(&stark, "r-eins", "a/kaputt.png"),
        Err(Fehlercode::NichtGefunden)
    );
    // no role in the room, no file, a path that is no upload path
    assert_eq!(
        datei(&stark, "r-ohne", "a/offen.png"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        datei(&stark, "gibt-es-nicht", "a/offen.png"),
        Err(Fehlercode::NichtGefunden)
    );
    assert_eq!(
        datei(&stark, "r-eins", "a/fehlt.png"),
        Err(Fehlercode::NichtGefunden)
    );
    for pfad in [
        "a/offen.png.md",
        "a/../a/offen.png",
        "a/offen.svg",
        "",
        "/a/offen.png",
    ] {
        assert_eq!(
            datei(&stark, "r-eins", pfad),
            Err(Fehlercode::NichtGefunden),
            "{pfad}"
        );
    }
    // Forgejo mute is an error and not a missing file
    *f.datei_fehler.lock().unwrap() = Some(Fehlercode::ForgejoStumm);
    assert_eq!(
        datei(&stark, "r-eins", "a/offen.png"),
        Err(Fehlercode::ForgejoStumm)
    );
}

#[test]
fn the_rights_are_built_from_the_configuration() {
    let ordner = std::env::temp_dir().join(format!("braind-rechte-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let datei = ordner.join("client");
    let mut k = lage().konfig;
    k.client_geheimnis_datei = datei.clone();
    let stelle = || -> Arc<dyn Stelle> { Arc::new(FakeStelle::neu()) };
    // no file, an empty file and a file of blanks
    assert_eq!(
        ForgejoRaeume::aus_konfig(&k, stelle()).err(),
        Some(Startfehler::KonfigUngueltig)
    );
    std::fs::write(&datei, "").unwrap();
    assert_eq!(
        ForgejoRaeume::aus_konfig(&k, stelle()).err(),
        Some(Startfehler::KonfigUngueltig)
    );
    std::fs::write(&datei, " \n").unwrap();
    assert_eq!(
        ForgejoRaeume::aus_konfig(&k, stelle()).err(),
        Some(Startfehler::KonfigUngueltig)
    );
    // a secret with a line break at its end
    std::fs::write(&datei, "geheimnis\n").unwrap();
    assert!(ForgejoRaeume::aus_konfig(&k, stelle()).is_ok());
    // a base that is no loopback address and an empty client
    k.forgejo_basis = "http://git.example.test:3000".to_owned();
    assert_eq!(
        ForgejoRaeume::aus_konfig(&k, stelle()).err(),
        Some(Startfehler::KonfigUngueltig)
    );
    k.forgejo_basis = "http://127.0.0.1:3000".to_owned();
    k.client_id = String::new();
    assert_eq!(
        ForgejoRaeume::aus_konfig(&k, stelle()).err(),
        Some(Startfehler::KonfigUngueltig)
    );
    std::fs::remove_dir_all(&ordner).unwrap();
}

#[test]
fn the_floor_of_the_cloud_is_a_rule_of_its_own_and_does_not_rest_on_the_gate() {
    let l = lage();
    let v = &l.vorgabe;
    // a unit of a customer never goes to a cloud route, with a release or without
    assert!(cloud_boden(
        v,
        "cloud-k",
        Some("oeffentlich"),
        Some("k-eins")
    ));
    assert!(cloud_boden(
        v,
        "cloud-c",
        Some("oeffentlich"),
        Some("k-eins")
    ));
    assert!(cloud_boden(v, "cloud-o", None, Some("k-zwei")));
    // a unit of the highest class never goes to a cloud route; a missing class is the default level, here the highest
    assert!(cloud_boden(v, "cloud-k", Some("kundendaten"), None));
    assert!(cloud_boden(v, "cloud-c", Some("kundendaten"), None));
    assert!(cloud_boden(v, "cloud-k", None, None));
    // a class the settings do not know and a route they do not know block
    assert!(cloud_boden(v, "cloud-c", Some("geheim"), None));
    assert!(cloud_boden(v, "cloud-c", Some(""), None));
    assert!(cloud_boden(v, "gibt-es-nicht", Some("oeffentlich"), None));
    assert!(cloud_boden(v, "", Some("oeffentlich"), None));
    // the classes below the highest one go to a cloud route
    assert!(!cloud_boden(v, "cloud-k", Some("vertraulich"), None));
    assert!(!cloud_boden(v, "cloud-c", Some("intern"), None));
    assert!(!cloud_boden(v, "cloud-o", Some("oeffentlich"), None));
    // a local route is not touched by the floor, with a customer or the highest class
    assert!(!cloud_boden(
        v,
        "lokal-l",
        Some("kundendaten"),
        Some("k-eins")
    ));
    assert!(!cloud_boden(v, "lokal-l", None, None));
    assert!(!cloud_boden(
        v,
        "lokal-m",
        Some("oeffentlich"),
        Some("k-eins")
    ));
}

#[test]
fn the_floor_of_the_cloud_follows_the_default_level_of_the_settings() {
    let v = Vorgabe::neu(
        klassen(),
        Some("intern".to_owned()),
        vec![
            route("cloud-c", Art::Cloud, Some("vertraulich")),
            route("lokal-l", Art::Lokal, Some("kundendaten")),
        ],
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    // a unit without a class has the default level `intern` and goes to the cloud; a customer still does not
    assert!(!cloud_boden(&v, "cloud-c", None, None));
    assert!(cloud_boden(&v, "cloud-c", None, Some("k-eins")));
    assert!(cloud_boden(&v, "cloud-c", Some("kundendaten"), None));
    assert!(!cloud_boden(&v, "lokal-l", None, Some("k-eins")));
}
